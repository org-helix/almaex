use std::borrow::Cow;
use std::cmp::Reverse;
use std::sync::Arc;

use chrono::{DateTime, Datelike, Local, NaiveDate};
use eframe::egui::{self, Align2, Color32, FontId, Sense, pos2, vec2};
use lucide_icons::Icon;

use crate::i18n::{Lang, lang, tr};
use crate::model::NoteSummary;
use crate::theme::{self, pal};

pub struct Group {
    pub title: String,
    pub notes: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Bucket {
    Pinned,
    Today,
    Week,
    Month,
    CalendarMonth(Reverse<(i32, u32)>),
    Older,
}

fn local_date_time(updated_at: &str) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(updated_at)
        .ok()
        .map(|date| date.with_timezone(&Local))
}

fn month_names(month: u32) -> (&'static str, &'static str) {
    let months = match lang() {
        Lang::Fr => [
            ("Janvier", "janv."),
            ("Février", "févr."),
            ("Mars", "mars"),
            ("Avril", "avr."),
            ("Mai", "mai"),
            ("Juin", "juin"),
            ("Juillet", "juil."),
            ("Août", "août"),
            ("Septembre", "sept."),
            ("Octobre", "oct."),
            ("Novembre", "nov."),
            ("Décembre", "déc."),
        ],
        Lang::En => [
            ("January", "Jan"),
            ("February", "Feb"),
            ("March", "Mar"),
            ("April", "Apr"),
            ("May", "May"),
            ("June", "Jun"),
            ("July", "Jul"),
            ("August", "Aug"),
            ("September", "Sep"),
            ("October", "Oct"),
            ("November", "Nov"),
            ("December", "Dec"),
        ],
    };
    months[(month - 1) as usize]
}

pub fn group(notes: &[NoteSummary], today: NaiveDate) -> Vec<Group> {
    let mut entries: Vec<_> = notes
        .iter()
        .enumerate()
        .map(|(index, note)| {
            let updated = local_date_time(&note.updated_at);
            let bucket = if note.pinned {
                Bucket::Pinned
            } else if let Some(date) = updated.as_ref().map(DateTime::date_naive) {
                match (today - date).num_days() {
                    ..=0 => Bucket::Today,
                    1..=7 => Bucket::Week,
                    8..=30 => Bucket::Month,
                    _ => Bucket::CalendarMonth(Reverse((date.year(), date.month()))),
                }
            } else {
                Bucket::Older
            };
            (bucket, Reverse(updated), index)
        })
        .collect();
    entries.sort_unstable();

    entries
        .chunk_by(|a, b| a.0 == b.0)
        .map(|entries| {
            let title = match entries[0].0 {
                Bucket::Pinned => tr("Épinglées", "Pinned").to_owned(),
                Bucket::Today => tr("Aujourd’hui", "Today").to_owned(),
                Bucket::Week => tr("7 derniers jours", "Previous 7 days").to_owned(),
                Bucket::Month => tr("30 derniers jours", "Previous 30 days").to_owned(),
                Bucket::CalendarMonth(Reverse((year, month))) => {
                    let (name, _) = month_names(month);
                    if year == today.year() {
                        name.to_owned()
                    } else {
                        format!("{name} {year}")
                    }
                }
                Bucket::Older => tr("Plus anciennes", "Older").to_owned(),
            };
            Group {
                title,
                notes: entries.iter().map(|entry| entry.2).collect(),
            }
        })
        .collect()
}

pub fn date_label(updated_at: &str, today: NaiveDate) -> String {
    let Some(updated) = local_date_time(updated_at) else {
        return String::new();
    };
    let date = updated.date_naive();
    if date == today {
        return updated.format("%H:%M").to_string();
    }

    let (_, month) = month_names(date.month());
    let day = date.day();
    let year = date.year();
    if year == today.year() {
        format!("{day} {month}")
    } else {
        format!("{day} {month} {year}")
    }
}

pub fn title_of(note: &NoteSummary) -> &str {
    if note.title.is_empty() {
        tr("Sans titre", "Untitled")
    } else {
        &note.title
    }
}

fn single_line(
    painter: &egui::Painter,
    text: &str,
    width: f32,
    font: FontId,
    color: Color32,
) -> Arc<egui::Galley> {
    let text = text.replace("\r\n", " ").replace(['\n', '\r'], " ");
    let mut job = egui::text::LayoutJob::simple(text, font, color, width.max(0.0));
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    painter.layout_job(job)
}

pub fn row(ui: &mut egui::Ui, note: &NoteSummary, date: &str, selected: bool) -> egui::Response {
    let colors = pal();
    let title = title_of(note);
    let folder = note.folder_name.as_deref().filter(|name| !name.is_empty());
    let height = if folder.is_some() { 68.0 } else { 52.0 };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, response.enabled(), selected, title)
    });

    let fill = if selected {
        colors.selected
    } else if response.hovered() {
        colors.fill_hover
    } else {
        Color32::TRANSPARENT
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8, fill);

    let inner = rect.shrink2(vec2(12.0, 0.0));
    let painter = painter.with_clip_rect(inner);
    let line = |text, font, color, offset, y| {
        let galley = single_line(&painter, text, inner.width() - offset, font, color);
        let pos = pos2(inner.left() + offset, rect.top() + y);
        painter.galley(
            Align2::LEFT_CENTER.anchor_size(pos, galley.size()).min,
            galley,
            color,
        );
    };
    let icon = |glyph: Icon, color, y| {
        painter.text(
            pos2(inner.left(), rect.top() + y),
            Align2::LEFT_CENTER,
            glyph.unicode(),
            FontId::new(12.0, theme::icons()),
            color,
        );
    };

    let title_offset = if note.pinned {
        icon(Icon::Pin, colors.accent, 17.0);
        17.0
    } else {
        0.0
    };
    line(
        title,
        FontId::new(14.0, theme::semibold()),
        colors.text,
        title_offset,
        17.0,
    );

    let subtitle: Cow<'_, str> = match (date.is_empty(), note.preview.is_empty()) {
        (true, _) => note.preview.as_str().into(),
        (_, true) => date.into(),
        (false, false) => format!("{date} · {}", note.preview).into(),
    };
    line(
        &subtitle,
        FontId::proportional(12.0),
        colors.muted,
        0.0,
        36.0,
    );
    if let Some(folder) = folder {
        icon(Icon::Folder, colors.muted, 53.0);
        line(folder, FontId::proportional(12.0), colors.muted, 17.0, 53.0);
    }
    response
}

pub fn card(
    ui: &mut egui::Ui,
    note: &NoteSummary,
    date: &str,
    selected: bool,
    width: f32,
) -> egui::Response {
    let colors = pal();
    let title = title_of(note);
    let (rect, response) = ui.allocate_exact_size(vec2(width, 150.0), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, response.enabled(), selected, title)
    });

    let fill = if selected {
        colors.selected
    } else if response.hovered() {
        colors.fill_hover
    } else {
        colors.fill
    };
    let painter = ui.painter_at(rect);
    let preview_box = egui::Rect::from_min_size(rect.min, vec2(width, 104.0));
    painter.rect_filled(preview_box, 12, fill);

    let inner = preview_box.shrink(10.0);
    let preview_painter = painter.with_clip_rect(inner);
    let mut text_rect = inner;
    if note.pinned {
        preview_painter.text(
            inner.right_top(),
            Align2::RIGHT_TOP,
            Icon::Pin.unicode(),
            FontId::new(12.0, theme::icons()),
            colors.accent,
        );
        text_rect.max.x -= 17.0;
    }
    let galley = preview_painter.layout(
        note.preview.clone(),
        FontId::proportional(11.0),
        colors.muted,
        text_rect.width().max(0.0),
    );
    preview_painter
        .with_clip_rect(text_rect)
        .galley(text_rect.min, galley, colors.muted);

    for (text, font, color, y) in [
        (
            title,
            FontId::new(13.0, theme::medium()),
            colors.text,
            119.0,
        ),
        (date, FontId::proportional(11.0), colors.muted, 136.0),
    ] {
        let galley = single_line(&painter, text, width - 20.0, font, color);
        let pos = pos2(rect.center().x, rect.top() + y);
        painter.galley(
            Align2::CENTER_CENTER.anchor_size(pos, galley.size()).min,
            galley,
            color,
        );
    }
    response
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::*;
    use crate::i18n::set_lang;

    fn midday(date: NaiveDate) -> String {
        Local
            .from_local_datetime(&date.and_hms_opt(12, 34, 0).unwrap())
            .single()
            .unwrap()
            .with_timezone(&Utc)
            .to_rfc3339()
    }

    fn note(updated_at: String, pinned: bool) -> NoteSummary {
        NoteSummary {
            id: String::new(),
            title: String::new(),
            folder_id: None,
            pinned,
            preview: String::new(),
            folder_name: None,
            updated_at,
        }
    }

    #[test]
    fn groups_notes_by_local_calendar_date() {
        set_lang(Lang::En);
        let today = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let days_ago = |days| midday(today - chrono::Duration::days(days));
        let notes = [
            note(days_ago(30), false),
            note(days_ago(7), false),
            note(days_ago(31), false),
            note(days_ago(8), false),
            note(days_ago(365), false),
            note("invalid".into(), false),
            note(days_ago(40), true),
            note(days_ago(0), false),
            note(days_ago(-1), false),
            note(days_ago(0), true),
            note(String::new(), false),
            note(days_ago(35), false),
        ];
        let groups = group(&notes, today);
        let groups: Vec<_> = groups
            .iter()
            .map(|group| (group.title.as_str(), group.notes.as_slice()))
            .collect();
        assert_eq!(
            groups,
            [
                ("Pinned", &[9, 6][..]),
                ("Today", &[8, 7][..]),
                ("Previous 7 days", &[1][..]),
                ("Previous 30 days", &[3, 0][..]),
                ("November", &[2, 11][..]),
                ("December 2025", &[4][..]),
                ("Older", &[5, 10][..]),
            ]
        );
    }

    #[test]
    fn formats_local_time_and_dates_in_both_languages() {
        set_lang(Lang::Fr);
        let today = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        let yesterday = midday(today.pred_opt().unwrap());
        assert_eq!(date_label(&midday(today), today), "12:34");
        assert_eq!(date_label(&yesterday, today), "6 déc.");
        set_lang(Lang::En);
        assert_eq!(date_label(&yesterday, today), "6 Dec");
        let last_year = midday(NaiveDate::from_ymd_opt(2025, 12, 6).unwrap());
        assert_eq!(date_label(&last_year, today), "6 Dec 2025");
        assert_eq!(date_label("invalid", today), "");
        assert_eq!(date_label("", today), "");
    }
}
