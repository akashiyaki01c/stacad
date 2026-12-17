use eframe::egui;

use crate::app::StacadApp;
use crate::model::display::{ToolMode, UiMode};

pub fn show(ui: &mut egui::Ui, app: &mut StacadApp) {
    if let Some((sel, refs)) = app.pending_delete.clone() {
        egui::Window::new("削除確認")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(format!(
                    "{} は {} 件から参照されています。削除すると参照切れになります。",
                    sel.label(),
                    refs
                ));
                ui.horizontal(|ui| {
                    if ui.button("削除する").clicked() {
                        app.confirm_pending_delete();
                    }
                    if ui.button("キャンセル").clicked() {
                        app.cancel_pending_delete();
                    }
                });
            });
    }
    if let Some(path) = app.pending_open.clone() {
        egui::Window::new("未保存の変更")
            .collapsible(false)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.label(format!(
                    "未保存の変更があります。{} を開きますか？",
                    path.display()
                ));
                ui.horizontal(|ui| {
                    if ui.button("開く").clicked() {
                        app.confirm_pending_open();
                    }
                    if ui.button("キャンセル").clicked() {
                        app.cancel_pending_open();
                    }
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
        ui.label("モード:");
        let prev = app.display.ui_mode;
        ui.selectable_value(&mut app.display.ui_mode, UiMode::Standard, "標準");
        ui.selectable_value(&mut app.display.ui_mode, UiMode::Detail, "詳細");
        if prev != app.display.ui_mode {
            app.display.show_nodes = app.display.ui_mode == UiMode::Detail;
            app.status = Some(match app.display.ui_mode {
                UiMode::Standard => "標準モード: Node/Edge/Port を隠します".to_string(),
                UiMode::Detail => "詳細モード: Node/Edge/Port を表示します".to_string(),
            });
        }
        ui.separator();
        ui.label("ツール:");
        let prev_tool = app.tool;
        ui.selectable_value(&mut app.tool, ToolMode::Select, "選択");
        ui.selectable_value(&mut app.tool, ToolMode::PlaceTurnout, "分岐器配置");
        ui.selectable_value(&mut app.tool, ToolMode::ConnectTrack, "線路作成");
        ui.selectable_value(&mut app.tool, ToolMode::PlaceSignal, "信号配置");
        ui.selectable_value(&mut app.tool, ToolMode::PlaceTrackCircuit, "軌道回路");
        ui.selectable_value(&mut app.tool, ToolMode::RouteEdit, "進路編集");
        if app.tool != ToolMode::ConnectTrack {
            app.pending_connect_from = None;
        }
        app.route_edit_mode = app.tool == ToolMode::RouteEdit;
        if prev_tool != app.tool {
            app.status = Some(match app.tool {
                ToolMode::Select => "選択モード".to_string(),
                ToolMode::PlaceTurnout => "分岐器配置: キャンバスをクリックして配置".to_string(),
                ToolMode::ConnectTrack => {
                    "線路作成: 始点（分岐器ポート/端点/空白）をクリック".to_string()
                }
                ToolMode::PlaceSignal => "信号配置: 線路(Edge)をクリック".to_string(),
                ToolMode::PlaceTrackCircuit => "軌道回路: 線路(Edge)をクリック".to_string(),
                ToolMode::RouteEdit => "進路編集: 進路を選択してEdgeを順にクリック".to_string(),
            });
        }
        ui.separator();
        ui.menu_button("表示", |ui| {
            ui.checkbox(&mut app.display.show_grid, "グリッド");
            ui.checkbox(&mut app.display.show_alignments, "線形");
            ui.checkbox(&mut app.display.show_edges, "線路(Edge)");
            ui.checkbox(&mut app.display.show_turnouts, "分岐器");
            ui.checkbox(&mut app.display.show_track_circuits, "軌道回路");
            ui.checkbox(&mut app.display.show_signals, "信号機");
            ui.checkbox(&mut app.display.show_labels, "ラベル");
            if app.display.ui_mode == UiMode::Detail {
                ui.checkbox(&mut app.display.show_nodes, "ノード(詳細)");
            }
        });
        ui.separator();
        ui.label(app.document.title());
    });
}
