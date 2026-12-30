//! `Strings` 구조체 ↔ 로케일 키 매핑 — Sprint 8 `S8-3` / `S8-4` / ADR-S8 §2.2 (`D-S8-2=A`).
//!
//! # 단일 출처
//!
//! 이 파일의 `KEYS` 배열이 **키 목록의 정본**이다. `assets/locales/*.json` 과 이 배열이
//! 어긋나면 단위 테스트가 실패한다(키 누락 0 · en 1:1). 필드를 추가할 때는 ① 여기 ②
//! `types.slint` 의 `Strings` ③ 두 JSON — 3곳만 고치면 된다.
//!
//! # 두 계층 (`S8-4`)
//!
//! 표면에 **보이는** 문자열은 Slint 가 `Strings` 하나로 받으므로 [`SLINT_KEYS`] 에 넣고
//! [`build()`] 에서 필드로 매핑한다. Rust 가 토스트·대화상자로 **동적** 생성하는 문자열은
//! [`KEYS`] 에만 등록하고 `i18n::tr()` / `i18n::tr_fmt()` 로 조회한다 — Slint 필드를
//! 만들면 아무도 읽지 않는 죽은 필드가 된다.

use super::{Catalog, lookup};

/// Rust 동적 문자열 전용 키(토스트·대화상자·알림) — `Strings` 필드가 없다.
pub const RUST_ONLY_KEYS: [&str; 31] = [
    // 파일 동작 토스트
    "toast.new_document",
    "toast.file_loaded",
    "toast.load_failed",
    "toast.saved",
    "toast.save_failed",
    "toast.saved_as",
    "toast.export_parse_failed",
    "toast.pdf_font_fallback",
    "toast.pdf_exported",
    "toast.pdf_failed",
    "toast.export_done",
    "toast.export_failed",
    "toast.format_unchanged",
    "toast.format_done",
    "toast.parse_error",
    "toast.table_tag_missing",
    "toast.settings_migration_failed",
    "toast.locale_read_failed",
    "toast.locale_parse_failed",
    // 표기·대화상자
    "label.unnamed_document",
    "dialog.save_changes",
    "dialog.recovery_title",
    "dialog.recovery_body",
    "dialog.recovery_recover",
    "dialog.recovery_discard",
    "dialog.recovery_defer",
    // 시작 시퀀스 알림
    "notice.recovered",
    "notice.discarded",
    "notice.discard_failed",
    "notice.deferred",
    "notice.start_fallback",
];

/// Slint `Strings` 필드와 1:1 인 키 — 순서가 `build()` 매핑 순서와 같다.
pub const SLINT_KEYS: [&str; 73] = [
    // 기존 표면 라벨 (S8-3)
    "sidebar.workspace",
    "sidebar.explorer",
    "sidebar.recent",
    "sidebar.guide",
    "sidebar.settings",
    "sidebar.cloud",
    "recent.title",
    "recent.empty",
    "explorer.title",
    "explorer.open_other",
    "explorer.untitled_path",
    "explorer.dirty",
    "explorer.clean",
    "explorer.lines_suffix",
    "guide.title",
    "cloud.title",
    "cloud.badge",
    "cloud.notice",
    "settings.title",
    "settings.table_edit_mode",
    // S8-4 sweep — 툴바·검색·안내·상태바
    "common.loading",
    "topbar.save",
    "toolbar.bold",
    "toolbar.italic",
    "toolbar.underline",
    "toolbar.array",
    // WS7-22 (UX3) — 인라인 서식 trio 진입점
    "toolbar.strike",
    "toolbar.highlight",
    "toolbar.color",
    // WS7-22 (UX3) — 블록 서식 진입점
    "toolbar.heading",
    "toolbar.list",
    "toolbar.quote",
    "toolbar.code",
    // WS7-23 (UX4) — 서식 묶음 접기 툴팁
    "toolbar.collapse",
    "search.find_next",
    "search.replace",
    "search.replace_all",
    "search.close",
    "guide.heading",
    "guide.list",
    "guide.quote",
    "guide.table",
    "guide.code",
    "guide.inline",
    "guide.highlight",
    "guide.footnote",
    "editor.code_block",
    "status.table_prefix",
    "status.line_prefix",
    "status.total_prefix",
    // S8-4 sweep — 메뉴·대화상자·설정 화면
    "menu.new_document",
    "menu.open_file",
    "menu.save_document",
    "menu.save_as",
    "menu.export_pdf",
    "menu.export_html",
    "menu.format_document",
    "menu.export_markdown",
    "dialog.open_title",
    "dialog.open_placeholder",
    "dialog.open_confirm",
    "settings.back_tooltip",
    "settings.table_edit_mode_desc",
    "settings.mode_hybrid",
    "settings.mode_text_only",
    "toast.formatting_saved",
    // S3-5 (`pgml-pdf-004`) — 정보(About)·내장 폰트 라이선스 고지
    "menu.about",
    "about.title",
    "about.font_notice",
    "about.license_link",
    "about.close",
    // ADR-004 — 빈 표 안내(F-7) · 각주 패널 제목(F-10)
    "table.empty_hint",
    "footnotes.panel_title",
];

/// 카탈로그 키 전량 — JSON·`KEYS` 가 1:1 로 유지된다.
pub const KEYS: [&str; 104] = [
    // ── Slint 표면 (73) ──
    "sidebar.workspace",
    "sidebar.explorer",
    "sidebar.recent",
    "sidebar.guide",
    "sidebar.settings",
    "sidebar.cloud",
    "recent.title",
    "recent.empty",
    "explorer.title",
    "explorer.open_other",
    "explorer.untitled_path",
    "explorer.dirty",
    "explorer.clean",
    "explorer.lines_suffix",
    "guide.title",
    "cloud.title",
    "cloud.badge",
    "cloud.notice",
    "settings.title",
    "settings.table_edit_mode",
    "common.loading",
    "topbar.save",
    "toolbar.bold",
    "toolbar.italic",
    "toolbar.underline",
    "toolbar.array",
    "toolbar.strike",
    "toolbar.highlight",
    "toolbar.color",
    "toolbar.heading",
    "toolbar.list",
    "toolbar.quote",
    "toolbar.code",
    "toolbar.collapse",
    "search.find_next",
    "search.replace",
    "search.replace_all",
    "search.close",
    "guide.heading",
    "guide.list",
    "guide.quote",
    "guide.table",
    "guide.code",
    "guide.inline",
    "guide.highlight",
    "guide.footnote",
    "editor.code_block",
    "status.table_prefix",
    "status.line_prefix",
    "status.total_prefix",
    "menu.new_document",
    "menu.open_file",
    "menu.save_document",
    "menu.save_as",
    "menu.export_pdf",
    "menu.export_html",
    "menu.format_document",
    "menu.export_markdown",
    "dialog.open_title",
    "dialog.open_placeholder",
    "dialog.open_confirm",
    "settings.back_tooltip",
    "settings.table_edit_mode_desc",
    "settings.mode_hybrid",
    "settings.mode_text_only",
    "toast.formatting_saved",
    "menu.about",
    "about.title",
    "about.font_notice",
    "about.license_link",
    "about.close",
    "table.empty_hint",
    "footnotes.panel_title",
    // ── Rust 동적 (31) ──
    "toast.new_document",
    "toast.file_loaded",
    "toast.load_failed",
    "toast.saved",
    "toast.save_failed",
    "toast.saved_as",
    "toast.export_parse_failed",
    "toast.pdf_font_fallback",
    "toast.pdf_exported",
    "toast.pdf_failed",
    "toast.export_done",
    "toast.export_failed",
    "toast.format_unchanged",
    "toast.format_done",
    "toast.parse_error",
    "toast.table_tag_missing",
    "toast.settings_migration_failed",
    "toast.locale_read_failed",
    "toast.locale_parse_failed",
    "label.unnamed_document",
    "dialog.save_changes",
    "dialog.recovery_title",
    "dialog.recovery_body",
    "dialog.recovery_recover",
    "dialog.recovery_discard",
    "dialog.recovery_defer",
    "notice.recovered",
    "notice.discarded",
    "notice.discard_failed",
    "notice.deferred",
    "notice.start_fallback",
];

/// 카탈로그를 Slint `Strings` 값으로 만든다.
///
/// Why 조회 함수를 거치는가: 사용자 편집 로케일이 일부 키를 비워도 ko 폴백으로 채워져
/// 빈 라벨이 생기지 않는다(`D-S8-3=A`).
pub fn build(cat: &Catalog) -> crate::Strings {
    let get = |key: &str| slint::SharedString::from(lookup(cat, key));
    crate::Strings {
        workspace: get("sidebar.workspace"),
        explorer: get("sidebar.explorer"),
        recent: get("sidebar.recent"),
        guide: get("sidebar.guide"),
        settings: get("sidebar.settings"),
        cloud: get("sidebar.cloud"),
        recent_title: get("recent.title"),
        recent_empty: get("recent.empty"),
        explorer_title: get("explorer.title"),
        explorer_open_other: get("explorer.open_other"),
        explorer_untitled_path: get("explorer.untitled_path"),
        explorer_dirty: get("explorer.dirty"),
        explorer_clean: get("explorer.clean"),
        explorer_lines_suffix: get("explorer.lines_suffix"),
        guide_title: get("guide.title"),
        cloud_title: get("cloud.title"),
        cloud_badge: get("cloud.badge"),
        cloud_notice: get("cloud.notice"),
        settings_title: get("settings.title"),
        settings_table_edit_mode: get("settings.table_edit_mode"),
        common_loading: get("common.loading"),
        topbar_save: get("topbar.save"),
        toolbar_bold: get("toolbar.bold"),
        toolbar_italic: get("toolbar.italic"),
        toolbar_underline: get("toolbar.underline"),
        toolbar_array: get("toolbar.array"),
        toolbar_strike: get("toolbar.strike"),
        toolbar_highlight: get("toolbar.highlight"),
        toolbar_color: get("toolbar.color"),
        toolbar_heading: get("toolbar.heading"),
        toolbar_list: get("toolbar.list"),
        toolbar_quote: get("toolbar.quote"),
        toolbar_code: get("toolbar.code"),
        toolbar_collapse: get("toolbar.collapse"),
        search_find_next: get("search.find_next"),
        search_replace: get("search.replace"),
        search_replace_all: get("search.replace_all"),
        search_close: get("search.close"),
        guide_heading: get("guide.heading"),
        guide_list: get("guide.list"),
        guide_quote: get("guide.quote"),
        guide_table: get("guide.table"),
        guide_code: get("guide.code"),
        guide_inline: get("guide.inline"),
        guide_highlight: get("guide.highlight"),
        guide_footnote: get("guide.footnote"),
        editor_code_block: get("editor.code_block"),
        status_table_prefix: get("status.table_prefix"),
        status_line_prefix: get("status.line_prefix"),
        status_total_prefix: get("status.total_prefix"),
        menu_new_document: get("menu.new_document"),
        menu_open_file: get("menu.open_file"),
        menu_save_document: get("menu.save_document"),
        menu_save_as: get("menu.save_as"),
        menu_export_pdf: get("menu.export_pdf"),
        menu_export_html: get("menu.export_html"),
        menu_format_document: get("menu.format_document"),
        menu_export_markdown: get("menu.export_markdown"),
        dialog_open_title: get("dialog.open_title"),
        dialog_open_placeholder: get("dialog.open_placeholder"),
        dialog_open_confirm: get("dialog.open_confirm"),
        settings_back_tooltip: get("settings.back_tooltip"),
        settings_table_edit_mode_desc: get("settings.table_edit_mode_desc"),
        settings_mode_hybrid: get("settings.mode_hybrid"),
        settings_mode_text_only: get("settings.mode_text_only"),
        toast_formatting_saved: get("toast.formatting_saved"),
        menu_about: get("menu.about"),
        about_title: get("about.title"),
        about_font_notice: get("about.font_notice"),
        about_license_link: get("about.license_link"),
        about_close: get("about.close"),
        table_empty_hint: get("table.empty_hint"),
        footnotes_panel_title: get("footnotes.panel_title"),
    }
}

#[cfg(test)]
mod tests {
    use super::{KEYS, RUST_ONLY_KEYS, SLINT_KEYS, build};
    use crate::i18n::{Catalog, Locale, embedded};

    #[test]
    fn every_key_exists_in_both_locales() {
        for locale in Locale::all() {
            let cat = embedded(locale);
            for key in KEYS {
                assert!(
                    cat.contains_key(key),
                    "{} 카탈로그에 '{key}' 가 없다 — JSON 과 KEYS 가 어긋났다",
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn every_catalog_key_is_declared_in_keys() {
        for locale in Locale::all() {
            for key in embedded(locale).keys() {
                assert!(
                    KEYS.contains(&key.as_str()),
                    "{} 의 '{key}' 가 KEYS 에 없다 — 선언되지 않은 죽은 키다",
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn slint_and_rust_key_sets_partition_keys() {
        // Why: 두 계층의 합집합이 KEYS 와 정확히 같아야 "Slint 필드 없는 표면 키"나
        //      "선언 안 된 동적 키"가 생기지 않는다.
        assert_eq!(
            SLINT_KEYS.len() + RUST_ONLY_KEYS.len(),
            KEYS.len(),
            "SLINT_KEYS + RUST_ONLY_KEYS 가 KEYS 를 분할해야 한다"
        );
        for key in SLINT_KEYS.iter().chain(RUST_ONLY_KEYS.iter()) {
            assert!(KEYS.contains(key), "'{key}' 가 KEYS 에 없다");
        }
        for key in KEYS {
            assert!(
                SLINT_KEYS.contains(&key) || RUST_ONLY_KEYS.contains(&key),
                "'{key}' 가 어느 계층에도 속하지 않는다"
            );
        }
        let mut sorted: Vec<&str> = KEYS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), KEYS.len(), "KEYS 에 중복 키가 있다");
    }

    #[test]
    fn empty_catalog_still_yields_korean_text() {
        // Why: 로딩이 전부 실패한 최악의 경우에도 빈 라벨이 아니어야 한다(D-S8-3).
        let strings = build(&Catalog::new());
        assert_eq!(strings.recent_empty, "최근 문서가 없습니다");
        assert_eq!(strings.explorer_open_other, "다른 파일 열기");
    }

    #[test]
    fn every_slint_key_is_non_empty_in_built_strings() {
        // Why: build() 매핑이 키를 빠뜨리면 필드가 키 원문 그대로 남는다 — 그 회귀를 잡는다.
        let strings = build(&embedded(Locale::Ko));
        let rendered: Vec<String> = vec![
            strings.workspace.to_string(),
            strings.explorer.to_string(),
            strings.recent.to_string(),
            strings.guide.to_string(),
            strings.settings.to_string(),
            strings.cloud.to_string(),
            strings.recent_title.to_string(),
            strings.recent_empty.to_string(),
            strings.explorer_title.to_string(),
            strings.explorer_open_other.to_string(),
            strings.explorer_untitled_path.to_string(),
            strings.explorer_dirty.to_string(),
            strings.explorer_clean.to_string(),
            strings.explorer_lines_suffix.to_string(),
            strings.guide_title.to_string(),
            strings.cloud_title.to_string(),
            strings.cloud_badge.to_string(),
            strings.cloud_notice.to_string(),
            strings.settings_title.to_string(),
            strings.settings_table_edit_mode.to_string(),
            strings.common_loading.to_string(),
            strings.topbar_save.to_string(),
            strings.toolbar_bold.to_string(),
            strings.toolbar_italic.to_string(),
            strings.toolbar_underline.to_string(),
            strings.toolbar_array.to_string(),
            strings.toolbar_strike.to_string(),
            strings.toolbar_highlight.to_string(),
            strings.toolbar_color.to_string(),
            strings.toolbar_heading.to_string(),
            strings.toolbar_list.to_string(),
            strings.toolbar_quote.to_string(),
            strings.toolbar_code.to_string(),
            strings.toolbar_collapse.to_string(),
            strings.search_find_next.to_string(),
            strings.search_replace.to_string(),
            strings.search_replace_all.to_string(),
            strings.search_close.to_string(),
            strings.guide_heading.to_string(),
            strings.guide_list.to_string(),
            strings.guide_quote.to_string(),
            strings.guide_table.to_string(),
            strings.guide_code.to_string(),
            strings.guide_inline.to_string(),
            strings.guide_highlight.to_string(),
            strings.guide_footnote.to_string(),
            strings.editor_code_block.to_string(),
            strings.status_table_prefix.to_string(),
            strings.status_line_prefix.to_string(),
            strings.status_total_prefix.to_string(),
            strings.menu_new_document.to_string(),
            strings.menu_open_file.to_string(),
            strings.menu_save_document.to_string(),
            strings.menu_save_as.to_string(),
            strings.menu_export_pdf.to_string(),
            strings.menu_export_html.to_string(),
            strings.menu_format_document.to_string(),
            strings.menu_export_markdown.to_string(),
            strings.dialog_open_title.to_string(),
            strings.dialog_open_placeholder.to_string(),
            strings.dialog_open_confirm.to_string(),
            strings.settings_back_tooltip.to_string(),
            strings.settings_table_edit_mode_desc.to_string(),
            strings.settings_mode_hybrid.to_string(),
            strings.settings_mode_text_only.to_string(),
            strings.toast_formatting_saved.to_string(),
            strings.menu_about.to_string(),
            strings.about_title.to_string(),
            strings.about_font_notice.to_string(),
            strings.about_license_link.to_string(),
            strings.about_close.to_string(),
            // ADR-004 — F-7 빈 표 안내 · F-10 각주 패널 제목
            strings.table_empty_hint.to_string(),
            strings.footnotes_panel_title.to_string(),
        ];
        assert_eq!(
            rendered.len(),
            SLINT_KEYS.len(),
            "build() 가 매핑한 필드 수가 SLINT_KEYS 와 다르다 — 필드 누락/과다"
        );
        for (text, key) in rendered.iter().zip(SLINT_KEYS.iter()) {
            assert!(!text.trim().is_empty(), "'{key}' 가 빈 라벨이다");
            assert_ne!(
                text, key,
                "'{key}' 가 키 원문으로 남았다 — build() 매핑 누락"
            );
        }
    }
}
