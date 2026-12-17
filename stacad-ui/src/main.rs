use eframe::egui::FontFamily;

mod app;
mod domain;
mod io;
mod model;
mod view;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1400.0, 900.0]),
        ..Default::default()
    };
    eframe::run_native(
        "stacad",
        options,
        Box::new(|cc| {
            setup_custom_fonts(&cc.egui_ctx);
            Ok(Box::new(app::StacadApp::default()))
        }),
    )
}

fn setup_custom_fonts(ctx: &eframe::egui::Context) {
    // フォント設定を取得
    let mut fonts = eframe::egui::FontDefinitions::default();

    // 日本語フォント（可変ウェイト）を追加
    fonts.font_data.insert(
        "noto_sans_jp".to_owned(),
        eframe::egui::FontData::from_static(include_bytes!(
            "./assets/NotoSansJP-VariableFont_wght.ttf"
        ))
        .into(),
    );

    // フォントファミリーに追加
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "noto_sans_jp".to_owned()); // 一番優先度高く追加

    // モノスペースフォントにも日本語フォントを追加
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("noto_sans_jp".to_owned());

    // フォント設定を適用
    ctx.set_fonts(fonts);
}
