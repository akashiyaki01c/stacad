use eframe::egui;

use crate::app::StacadApp;

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    if let Some((sel, refs)) = app.pending_delete.clone() {
        egui::Window::new("削除確認").collapsible(false).resizable(false).show(ui.ctx(), |ui| {
            ui.label(format!("{} は {} 件から参照されています。削除すると参照切れになります。", sel.label(), refs));
            ui.horizontal(|ui| {
                if ui.button("削除する").clicked() { app.confirm_pending_delete(); }
                if ui.button("キャンセル").clicked() { app.cancel_pending_delete(); }
            });
        });
    }
    if let Some(path) = app.pending_open.clone() {
        egui::Window::new("未保存の変更").collapsible(false).resizable(false).show(ui.ctx(), |ui| {
            ui.label(format!("未保存の変更があります。{} を開きますか？", path.display()));
            ui.horizontal(|ui| {
                if ui.button("開く").clicked() { app.confirm_pending_open(); }
                if ui.button("キャンセル").clicked() { app.cancel_pending_open(); }
            });
        });
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("開く").clicked() {
            app.open_dialog();
        }
        if ui.button("保存").clicked() {
            app.save();
        }
        if ui.button("別名保存").clicked() {
            app.save_as();
        }
        ui.separator();
        if ui.button("検証").clicked() {
            app.run_validation();
        }
        if ui.button("全体表示").clicked() {
            app.fit_view();
        }
        ui.separator();
        if ui.button("Typst出力").clicked() {
            app.export_typst_dialog();
        }
        if ui.button("PDF出力").clicked() {
            app.export_pdf_dialog();
        }
        ui.separator();
        ui.menu_button("表示", |ui| {
            ui.checkbox(&mut app.display.show_grid, "グリッド");
            ui.checkbox(&mut app.display.show_alignments, "線形");
            ui.checkbox(&mut app.display.show_nodes, "ノード");
            ui.checkbox(&mut app.display.show_edges, "エッジ");
            ui.checkbox(&mut app.display.show_turnouts, "分岐器");
            ui.checkbox(&mut app.display.show_track_circuits, "軌道回路");
            ui.checkbox(&mut app.display.show_signals, "信号機");
            ui.checkbox(&mut app.display.show_labels, "ラベル");
            ui.separator();
            ui.checkbox(&mut app.route_edit_mode, "Route編集モード(Edgeクリックでpath追加)");
        });
        ui.separator();
        ui.label(app.document.title());
    });
}
