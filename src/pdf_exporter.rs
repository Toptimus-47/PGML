use printpdf::*;

pub fn export_to_pdf(lines: &[String], target_path: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 1. 문서 생성 (v0.10.0에서는 제목만 필요하며 페이지/레이어는 나중에 with_pages로 조립)
    let mut doc = PdfDocument::new("PGML Exported Document");

    // 2. 한국 시스템에 존재하는 한글 폰트 자동 검색 및 로드
    let prefs = crate::config::load_preferences();

    let mut font_handle = None;
    for path in &prefs.font_paths {
        if std::path::Path::new(path).exists() {
            if let Ok(bytes) = std::fs::read(path) {
                if let Some(parsed_font) = ParsedFont::from_bytes(&bytes, 0, &mut Vec::new()) {
                    let font_id = doc.add_font(&parsed_font);
                    font_handle = Some(ops::PdfFontHandle::External(font_id));
                    break;
                }
            }
        }
    }

    // 폴백 빌트인 헬베티카
    let font_handle = font_handle.unwrap_or(ops::PdfFontHandle::Builtin(BuiltinFont::Helvetica));

    // 3. 페이지 레이아웃 처리 및 Op 생성
    let margin_left = Mm(20.0);
    let mut current_y = Mm(270.0);
    let line_height = Mm(6.0);
    let page_bottom_limit = Mm(25.0);

    let mut pages = Vec::new();
    let mut current_ops = Vec::new();

    current_ops.push(Op::StartTextSection);
    current_ops.push(Op::SetFont {
        font: font_handle.clone(),
        size: Pt(11.0),
    });

    for line in lines {
        if current_y < page_bottom_limit {
            // 현재 페이지 마감
            current_ops.push(Op::EndTextSection);
            pages.push(PdfPage::new(Mm(210.0), Mm(297.0), current_ops));

            // 새 페이지 생성
            current_ops = Vec::new();
            current_ops.push(Op::StartTextSection);
            current_ops.push(Op::SetFont {
                font: font_handle.clone(),
                size: Pt(11.0),
            });
            current_y = Mm(270.0);
        }

        if !line.is_empty() {
            // 텍스트 위치 잡고 출력
            current_ops.push(Op::SetTextCursor {
                pos: Point::new(margin_left, current_y),
            });
            current_ops.push(Op::ShowText {
                items: vec![TextItem::Text(line.clone())],
            });
        }
        current_y -= line_height;
    }

    // 마지막 남은 페이지 마감 및 주입
    current_ops.push(Op::EndTextSection);
    pages.push(PdfPage::new(Mm(210.0), Mm(297.0), current_ops));

    doc.with_pages(pages);

    // 4. PDF 문서 저장
    let bytes = doc.save(&PdfSaveOptions::default(), &mut Vec::new());
    std::fs::write(target_path, bytes)?;

    Ok(())
}
