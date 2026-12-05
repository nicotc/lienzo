//! Interfaz principal: barra de herramientas, panel de propiedades y lienzo.

use egui::{
    Color32, CornerRadius, FontId, Key, KeyboardShortcut, Modifiers, PointerButton, Pos2, Rect,
    Sense, Stroke, StrokeKind, Vec2,
};

use crate::export;
use crate::history::History;
use crate::model::{ArrowHead, Document, Id, Rgba, Shape, ShapeKind};
use crate::platform;
use crate::view::Camera;

const STORAGE_KEY: &str = "lienzo_documento";
const GRID: f32 = 20.0;
const HANDLE_PX: f32 = 7.0;
const ACCENT: Color32 = Color32::from_rgb(35, 120, 230);
const CANVAS_BG: Color32 = Color32::from_rgb(246, 247, 249);
const GRID_COLOR: Color32 = Color32::from_rgb(232, 235, 239);
const GRID_STRONG: Color32 = Color32::from_rgb(214, 218, 225);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Shape(ShapeKind),
    Connector,
}

/// Interacción de arrastre en curso. Todas las posiciones están en coordenadas del mundo.
enum Drag {
    None,
    Pan,
    Move {
        last: Pos2,
    },
    Marquee {
        start: Pos2,
        current: Pos2,
    },
    Create {
        kind: ShapeKind,
        start: Pos2,
        current: Pos2,
    },
    Connect {
        from: Id,
        current: Pos2,
    },
    Resize {
        id: Id,
        anchor: Pos2,
    },
}

pub struct DiagramApp {
    doc: Document,
    history: History,
    camera: Camera,
    tool: Tool,
    selection: Vec<Id>,
    selected_connector: Option<Id>,
    drag: Drag,
    editing: Option<Id>,
    edit_needs_focus: bool,
    /// Evita apilar una entrada de historial por cada frame mientras se arrastra un slider.
    prop_edit_active: bool,
    show_grid: bool,
    snap: bool,
    file_path: Option<String>,
    json_window: Option<String>,
    status: String,
    fit_on_next_frame: bool,
}

fn pos(p: [f32; 2]) -> Pos2 {
    Pos2::new(p[0], p[1])
}

fn arr(p: Pos2) -> [f32; 2] {
    [p.x, p.y]
}

fn color(c: Rgba) -> Color32 {
    let [r, g, b, a] = c.0;
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn rgba(c: Color32) -> Rgba {
    Rgba(c.to_srgba_unmultiplied())
}

fn shape_rect(s: &Shape) -> Rect {
    Rect::from_min_max(pos(s.min()), pos(s.max()))
}

fn snap_value(v: f32, enabled: bool) -> f32 {
    if enabled {
        (v / (GRID / 2.0)).round() * (GRID / 2.0)
    } else {
        v
    }
}

impl DiagramApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Light);
        let doc = cc
            .storage
            .and_then(|s| s.get_string(STORAGE_KEY))
            .and_then(|json| Document::from_json(&json).ok())
            .unwrap_or_else(sample_document);
        Self {
            doc,
            history: History::default(),
            camera: Camera::default(),
            tool: Tool::Select,
            selection: Vec::new(),
            selected_connector: None,
            drag: Drag::None,
            editing: None,
            edit_needs_focus: false,
            prop_edit_active: false,
            show_grid: true,
            snap: true,
            file_path: None,
            json_window: None,
            status: String::new(),
            fit_on_next_frame: true,
        }
    }

    // ---------------------------------------------------------------- acciones

    fn checkpoint(&mut self) {
        self.history.push(self.doc.clone());
    }

    fn clear_selection(&mut self) {
        self.selection.clear();
        self.selected_connector = None;
    }

    fn select_only(&mut self, id: Id) {
        self.selection = vec![id];
        self.selected_connector = None;
    }

    fn delete_selection(&mut self) {
        if self.selection.is_empty() && self.selected_connector.is_none() {
            return;
        }
        self.checkpoint();
        let ids = std::mem::take(&mut self.selection);
        self.doc.remove_shapes(&ids);
        if let Some(c) = self.selected_connector.take() {
            self.doc.remove_connector(c);
        }
        self.editing = None;
    }

    fn duplicate_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint();
        self.selection = self.doc.duplicate(&self.selection, [GRID, GRID]);
        self.selected_connector = None;
    }

    fn undo(&mut self) {
        if self.history.undo(&mut self.doc) {
            self.after_history_change();
        }
    }

    fn redo(&mut self) {
        if self.history.redo(&mut self.doc) {
            self.after_history_change();
        }
    }

    fn after_history_change(&mut self) {
        let doc = &self.doc;
        self.selection.retain(|id| doc.shape(*id).is_some());
        if let Some(c) = self.selected_connector {
            if doc.connector(c).is_none() {
                self.selected_connector = None;
            }
        }
        self.editing = None;
        self.drag = Drag::None;
    }

    fn start_editing(&mut self, id: Id) {
        self.checkpoint();
        self.select_only(id);
        self.editing = Some(id);
        self.edit_needs_focus = true;
    }

    fn nudge(&mut self, d: Vec2) {
        if self.selection.is_empty() {
            return;
        }
        self.checkpoint();
        for id in self.selection.clone() {
            if let Some(s) = self.doc.shape_mut(id) {
                s.pos[0] += d.x;
                s.pos[1] += d.y;
            }
        }
    }

    fn fit_view(&mut self) {
        if let Some((min, max)) = self.doc.bounds() {
            self.camera.fit(Rect::from_min_max(pos(min), pos(max)));
        }
    }

    fn new_document(&mut self) {
        self.checkpoint();
        self.doc = Document::default();
        self.file_path = None;
        self.clear_selection();
        self.editing = None;
        self.status = "Documento nuevo".into();
    }

    fn load_json(&mut self, json: &str, path: Option<String>) -> bool {
        match Document::from_json(json) {
            Ok(doc) => {
                self.checkpoint();
                self.doc = doc;
                self.file_path = path;
                self.clear_selection();
                self.editing = None;
                self.fit_on_next_frame = true;
                self.status = "Diagrama cargado".into();
                true
            }
            Err(e) => {
                self.status = format!("JSON inválido: {e}");
                false
            }
        }
    }

    fn open(&mut self) {
        if !platform::CAN_OPEN_FILES {
            self.json_window = Some(String::new());
            self.status = "Pegá el JSON del diagrama y tocá «Cargar»".into();
            return;
        }
        match platform::open_text("Diagrama Lienzo", "json") {
            Ok(Some((path, content))) => {
                self.load_json(&content, Some(path));
            }
            Ok(None) => {}
            Err(e) => self.status = format!("No se pudo abrir: {e}"),
        }
    }

    fn save(&mut self, save_as: bool) {
        let json = match self.doc.to_json() {
            Ok(j) => j,
            Err(e) => {
                self.status = format!("Error al serializar: {e}");
                return;
            }
        };
        let known = if save_as {
            None
        } else {
            self.file_path.as_deref()
        };
        match platform::save_text("diagrama.json", "Diagrama Lienzo", "json", &json, known) {
            Ok(Some(path)) => {
                self.status = format!("Guardado en {path}");
                if platform::CAN_OPEN_FILES {
                    self.file_path = Some(path);
                }
            }
            Ok(None) => {}
            Err(e) => self.status = format!("No se pudo guardar: {e}"),
        }
    }

    fn export_svg(&mut self) {
        let svg = export::to_svg(&self.doc);
        match platform::save_text("diagrama.svg", "Imagen SVG", "svg", &svg, None) {
            Ok(Some(path)) => self.status = format!("Exportado a {path}"),
            Ok(None) => {}
            Err(e) => self.status = format!("No se pudo exportar: {e}"),
        }
    }

    // ---------------------------------------------------------------- atajos

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = |key| KeyboardShortcut::new(Modifiers::COMMAND, key);
        let cmd_shift = |key| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, key);

        // Atajos con Ctrl/Cmd: funcionan aunque haya un campo de texto con foco,
        // salvo deshacer/rehacer, que el campo de texto maneja por su cuenta.
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::S))) {
            self.save(false);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd_shift(Key::S))) {
            self.save(true);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::O))) {
            self.open();
        }

        if ctx.wants_keyboard_input() {
            return;
        }

        if ctx.input_mut(|i| i.consume_shortcut(&cmd_shift(Key::Z))) {
            self.redo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::Z))) {
            self.undo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::Y))) {
            self.redo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::D))) {
            self.duplicate_selection();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::A))) {
            self.selection = self.doc.shapes.iter().map(|s| s.id).collect();
            self.selected_connector = None;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::Num0))) {
            self.camera.reset_zoom();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::Num1))) {
            self.fit_view();
        }

        let (pressed, shift, plain) = ctx.input(|i| {
            let keys = [
                Key::Delete,
                Key::Backspace,
                Key::Escape,
                Key::Enter,
                Key::V,
                Key::R,
                Key::U,
                Key::O,
                Key::D,
                Key::T,
                Key::C,
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
            ];
            let pressed: Vec<Key> = keys.into_iter().filter(|k| i.key_pressed(*k)).collect();
            let plain = !i.modifiers.command && !i.modifiers.alt;
            (pressed, i.modifiers.shift, plain)
        });
        if !plain {
            return;
        }
        let step = if shift { GRID } else { 1.0 };
        for key in pressed {
            match key {
                Key::Delete | Key::Backspace => self.delete_selection(),
                Key::Escape => {
                    self.tool = Tool::Select;
                    self.clear_selection();
                    self.drag = Drag::None;
                }
                Key::Enter => {
                    if let [id] = self.selection[..] {
                        self.start_editing(id);
                    }
                }
                Key::V => self.tool = Tool::Select,
                Key::R => self.tool = Tool::Shape(ShapeKind::Rectangle),
                Key::U => self.tool = Tool::Shape(ShapeKind::RoundedRect),
                Key::O => self.tool = Tool::Shape(ShapeKind::Ellipse),
                Key::D => self.tool = Tool::Shape(ShapeKind::Diamond),
                Key::T => self.tool = Tool::Shape(ShapeKind::Text),
                Key::C => self.tool = Tool::Connector,
                Key::ArrowLeft => self.nudge(Vec2::new(-step, 0.0)),
                Key::ArrowRight => self.nudge(Vec2::new(step, 0.0)),
                Key::ArrowUp => self.nudge(Vec2::new(0.0, -step)),
                Key::ArrowDown => self.nudge(Vec2::new(0.0, step)),
                _ => {}
            }
        }
    }

    // ---------------------------------------------------------------- paneles

    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("barra_superior").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("Archivo", |ui| {
                    if ui.button("Nuevo").clicked() {
                        self.new_document();
                        ui.close_menu();
                    }
                    if ui.button("Abrir…  (Ctrl+O)").clicked() {
                        self.open();
                        ui.close_menu();
                    }
                    if ui.button("Guardar  (Ctrl+S)").clicked() {
                        self.save(false);
                        ui.close_menu();
                    }
                    if ui.button("Guardar como…").clicked() {
                        self.save(true);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Exportar SVG…").clicked() {
                        self.export_svg();
                        ui.close_menu();
                    }
                    if ui.button("Ver / pegar JSON…").clicked() {
                        self.json_window = Some(self.doc.to_json().unwrap_or_default());
                        ui.close_menu();
                    }
                });
                ui.menu_button("Editar", |ui| {
                    if ui
                        .add_enabled(
                            self.history.can_undo(),
                            egui::Button::new("Deshacer  (Ctrl+Z)"),
                        )
                        .clicked()
                    {
                        self.undo();
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            self.history.can_redo(),
                            egui::Button::new("Rehacer  (Ctrl+Shift+Z)"),
                        )
                        .clicked()
                    {
                        self.redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Duplicar  (Ctrl+D)").clicked() {
                        self.duplicate_selection();
                        ui.close_menu();
                    }
                    if ui.button("Eliminar  (Supr)").clicked() {
                        self.delete_selection();
                        ui.close_menu();
                    }
                    if ui.button("Seleccionar todo  (Ctrl+A)").clicked() {
                        self.selection = self.doc.shapes.iter().map(|s| s.id).collect();
                        ui.close_menu();
                    }
                });
                ui.menu_button("Ver", |ui| {
                    ui.checkbox(&mut self.show_grid, "Mostrar grilla");
                    ui.checkbox(&mut self.snap, "Ajustar a la grilla");
                    ui.separator();
                    if ui.button("Zoom 100 %  (Ctrl+0)").clicked() {
                        self.camera.reset_zoom();
                        ui.close_menu();
                    }
                    if ui.button("Encuadrar todo  (Ctrl+1)").clicked() {
                        self.fit_view();
                        ui.close_menu();
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tool, Tool::Select, "⬉ Seleccionar (V)");
                ui.separator();
                for (kind, key) in [
                    (ShapeKind::Rectangle, "R"),
                    (ShapeKind::RoundedRect, "U"),
                    (ShapeKind::Ellipse, "O"),
                    (ShapeKind::Diamond, "D"),
                    (ShapeKind::Text, "T"),
                ] {
                    ui.selectable_value(
                        &mut self.tool,
                        Tool::Shape(kind),
                        format!("{} ({key})", kind.label()),
                    );
                }
                ui.separator();
                ui.selectable_value(&mut self.tool, Tool::Connector, "↗ Conector (C)");
            });
            ui.add_space(2.0);
        });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("barra_estado").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{:.0} %", self.camera.zoom * 100.0));
                ui.separator();
                ui.label(format!(
                    "{} formas · {} conectores",
                    self.doc.shapes.len(),
                    self.doc.connectors.len()
                ));
                ui.separator();
                if let Some(p) = &self.file_path {
                    ui.label(p);
                    ui.separator();
                }
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak("Rueda: desplazar · Ctrl+rueda: zoom · Espacio/botón medio + arrastrar: mover vista");
                });
            });
        });
    }

    fn properties_panel(&mut self, ctx: &egui::Context) {
        let before = self.doc.clone();
        egui::SidePanel::right("propiedades")
            .resizable(true)
            .default_width(230.0)
            .show(ctx, |ui| {
                ui.heading("Propiedades");
                ui.separator();
                if let Some(cid) = self.selected_connector {
                    self.connector_properties(ui, cid);
                } else if let [id] = self.selection[..] {
                    self.shape_properties(ui, id);
                } else if !self.selection.is_empty() {
                    self.multi_properties(ui);
                } else {
                    ui.label("Seleccioná una forma o un conector para editarlo.");
                    ui.add_space(8.0);
                    ui.weak("Doble clic en una forma para escribir. Doble clic en el lienzo vacío crea un texto.");
                }
            });

        if self.doc != before && !self.prop_edit_active {
            self.history.push(before);
            self.prop_edit_active = true;
        }
        let idle = ctx.input(|i| !i.pointer.any_down()) && !ctx.wants_keyboard_input();
        if idle {
            self.prop_edit_active = false;
        }
    }

    fn shape_properties(&mut self, ui: &mut egui::Ui, id: Id) {
        let mut to_front = false;
        let mut to_back = false;
        let Some(s) = self.doc.shape_mut(id) else {
            return;
        };
        egui::Grid::new("props_forma")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Tipo");
                egui::ComboBox::from_id_salt("tipo_forma")
                    .selected_text(s.kind.label())
                    .show_ui(ui, |ui| {
                        for k in ShapeKind::ALL {
                            ui.selectable_value(&mut s.kind, k, k.label());
                        }
                    });
                ui.end_row();

                ui.label("Relleno");
                color_button(ui, &mut s.fill);
                ui.end_row();

                ui.label("Borde");
                color_button(ui, &mut s.stroke);
                ui.end_row();

                ui.label("Grosor");
                ui.add(egui::Slider::new(&mut s.stroke_width, 0.0..=12.0));
                ui.end_row();

                ui.label("Texto");
                color_button(ui, &mut s.text_color);
                ui.end_row();

                ui.label("Tamaño letra");
                ui.add(egui::Slider::new(&mut s.font_size, 6.0..=96.0));
                ui.end_row();

                ui.label("Posición");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut s.pos[0]).prefix("x "));
                    ui.add(egui::DragValue::new(&mut s.pos[1]).prefix("y "));
                });
                ui.end_row();

                ui.label("Tamaño");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut s.size[0])
                            .range(10.0..=5000.0)
                            .prefix("an "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut s.size[1])
                            .range(10.0..=5000.0)
                            .prefix("al "),
                    );
                });
                ui.end_row();
            });
        ui.add_space(6.0);
        ui.label("Contenido");
        ui.add(
            egui::TextEdit::multiline(&mut s.text)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            to_front = ui.button("Traer al frente").clicked();
            to_back = ui.button("Enviar al fondo").clicked();
        });
        if to_front {
            self.doc.bring_to_front(&[id]);
        }
        if to_back {
            self.doc.send_to_back(&[id]);
        }
    }

    fn multi_properties(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("{} formas seleccionadas", self.selection.len()));
        ui.add_space(6.0);
        let first = self.selection[0];
        let Some(proto) = self.doc.shape(first).cloned() else {
            return;
        };
        let (mut fill, mut stroke, mut text_color) = (proto.fill, proto.stroke, proto.text_color);
        let mut changed = false;
        egui::Grid::new("props_multi")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("Relleno");
                changed |= color_button(ui, &mut fill);
                ui.end_row();
                ui.label("Borde");
                changed |= color_button(ui, &mut stroke);
                ui.end_row();
                ui.label("Texto");
                changed |= color_button(ui, &mut text_color);
                ui.end_row();
            });
        if changed {
            for id in &self.selection {
                if let Some(s) = self.doc.shape_mut(*id) {
                    if fill != proto.fill {
                        s.fill = fill;
                    }
                    if stroke != proto.stroke {
                        s.stroke = stroke;
                    }
                    if text_color != proto.text_color {
                        s.text_color = text_color;
                    }
                }
            }
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Traer al frente").clicked() {
                self.doc.bring_to_front(&self.selection);
            }
            if ui.button("Enviar al fondo").clicked() {
                self.doc.send_to_back(&self.selection);
            }
        });
    }

    fn connector_properties(&mut self, ui: &mut egui::Ui, id: Id) {
        let Some(c) = self.doc.connector_mut(id) else {
            return;
        };
        egui::Grid::new("props_conector")
            .num_columns(2)
            .spacing([8.0, 6.0])
            .show(ui, |ui| {
                ui.label("Etiqueta");
                ui.text_edit_singleline(&mut c.label);
                ui.end_row();
                ui.label("Color");
                color_button(ui, &mut c.color);
                ui.end_row();
                ui.label("Grosor");
                ui.add(egui::Slider::new(&mut c.width, 1.0..=10.0));
                ui.end_row();
                ui.label("Flecha");
                let mut arrow = c.end == ArrowHead::Arrow;
                if ui.checkbox(&mut arrow, "al final").changed() {
                    c.end = if arrow {
                        ArrowHead::Arrow
                    } else {
                        ArrowHead::None
                    };
                }
                ui.end_row();
            });
        ui.add_space(6.0);
        if ui.button("Invertir dirección").clicked() {
            std::mem::swap(&mut c.from, &mut c.to);
        }
    }

    fn json_window(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.json_window.take() else {
            return;
        };
        let mut open = true;
        let mut load = false;
        egui::Window::new("JSON del diagrama")
            .open(&mut open)
            .default_size([520.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Cargar este JSON").clicked() {
                        load = true;
                    }
                    if ui.button("Copiar").clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                    if ui.button("Refrescar desde el lienzo").clicked() {
                        text = self.doc.to_json().unwrap_or_default();
                    }
                });
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(20),
                    );
                });
            });
        if load && self.load_json(&text, None) {
            return;
        }
        if open {
            self.json_window = Some(text);
        }
    }

    // ---------------------------------------------------------------- lienzo

    fn handle_at(&self, p: Pos2) -> Option<(Id, Pos2)> {
        let [id] = self.selection[..] else {
            return None;
        };
        let s = self.doc.shape(id)?;
        let r = shape_rect(s);
        let tol = HANDLE_PX / self.camera.zoom;
        let corners = [
            (r.left_top(), r.right_bottom()),
            (r.right_top(), r.left_bottom()),
            (r.left_bottom(), r.right_top()),
            (r.right_bottom(), r.left_top()),
        ];
        corners
            .into_iter()
            .find(|(corner, _)| (*corner - p).length() <= tol)
            .map(|(_, anchor)| (id, anchor))
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        self.camera.viewport = response.rect;
        if self.fit_on_next_frame {
            self.fit_on_next_frame = false;
            if self.doc.shapes.is_empty() {
                self.camera = Camera {
                    viewport: response.rect,
                    ..Camera::default()
                };
            } else {
                self.fit_view();
            }
        }

        self.handle_view_input(ui, &response);
        self.handle_pointer(ui, &response);

        painter.rect_filled(response.rect, 0.0, CANVAS_BG);
        if self.show_grid {
            self.paint_grid(&painter);
        }
        self.paint_document(&painter);
        self.paint_overlays(&painter);

        if let Some(cursor) = self.cursor_for(ui, &response) {
            ui.ctx().set_cursor_icon(cursor);
        }

        self.text_editor(ui);
    }

    fn handle_view_input(&mut self, ui: &egui::Ui, response: &egui::Response) {
        if !response.hovered() {
            return;
        }
        let (scroll, zoom, hover) =
            ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        if zoom != 1.0 {
            if let Some(p) = hover {
                self.camera.zoom_at(p, zoom);
            }
        } else if scroll != Vec2::ZERO {
            self.camera.pan += scroll;
        }
    }

    fn handle_pointer(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let (shift, space, press_origin, latest) = ui.input(|i| {
            (
                i.modifiers.shift,
                i.key_down(Key::Space),
                i.pointer.press_origin(),
                i.pointer.latest_pos(),
            )
        });
        let world = latest.map(|p| self.camera.s2w(p));

        // --- comienzo de arrastre
        let middle = response.drag_started_by(PointerButton::Middle);
        let primary = response.drag_started_by(PointerButton::Primary);
        if middle || (primary && space) {
            self.drag = Drag::Pan;
        } else if primary {
            if let Some(origin) = press_origin {
                let w = self.camera.s2w(origin);
                self.begin_drag(w, shift);
            }
        }

        // --- durante el arrastre
        if response.dragged() {
            let delta = response.drag_delta();
            if let Some(w) = world {
                match &mut self.drag {
                    Drag::None => {}
                    Drag::Pan => self.camera.pan += delta,
                    Drag::Move { last } => {
                        let d = w - *last;
                        *last = w;
                        for id in &self.selection {
                            if let Some(s) = self.doc.shape_mut(*id) {
                                s.pos[0] += d.x;
                                s.pos[1] += d.y;
                            }
                        }
                    }
                    Drag::Marquee { current, .. }
                    | Drag::Create { current, .. }
                    | Drag::Connect { current, .. } => *current = w,
                    Drag::Resize { id, anchor } => {
                        let r = Rect::from_two_pos(*anchor, w);
                        if let Some(s) = self.doc.shape_mut(*id) {
                            s.pos = arr(r.min);
                            s.size = [r.width().max(10.0), r.height().max(10.0)];
                        }
                    }
                }
            }
        }

        // --- fin del arrastre
        if response.drag_stopped() {
            let drag = std::mem::replace(&mut self.drag, Drag::None);
            self.end_drag(drag, shift);
        }

        // --- clics
        if response.clicked() {
            if let Some(w) = world {
                self.click(w, shift);
            }
        }
        if response.double_clicked() {
            if let Some(w) = world {
                match self.doc.hit_test(arr(w)) {
                    Some(id) => self.start_editing(id),
                    None => {
                        if self.tool == Tool::Select {
                            self.checkpoint();
                            let size = ShapeKind::Text.default_size();
                            let id = self.doc.add_shape(
                                ShapeKind::Text,
                                [w.x - size[0] / 2.0, w.y - size[1] / 2.0],
                                size,
                            );
                            self.editing = Some(id);
                            self.edit_needs_focus = true;
                            self.select_only(id);
                        }
                    }
                }
            }
        }
    }

    fn begin_drag(&mut self, w: Pos2, shift: bool) {
        self.editing = None;
        self.drag = match self.tool {
            Tool::Select => {
                if let Some((id, anchor)) = self.handle_at(w) {
                    self.checkpoint();
                    Drag::Resize { id, anchor }
                } else if let Some(id) = self.doc.hit_test(arr(w)) {
                    if !self.selection.contains(&id) {
                        if !shift {
                            self.selection.clear();
                        }
                        self.selection.push(id);
                    }
                    self.selected_connector = None;
                    self.checkpoint();
                    Drag::Move { last: w }
                } else {
                    if !shift {
                        self.clear_selection();
                    }
                    Drag::Marquee {
                        start: w,
                        current: w,
                    }
                }
            }
            Tool::Shape(kind) => Drag::Create {
                kind,
                start: w,
                current: w,
            },
            Tool::Connector => match self.doc.hit_test(arr(w)) {
                Some(from) => Drag::Connect { from, current: w },
                None => Drag::None,
            },
        };
    }

    fn end_drag(&mut self, drag: Drag, shift: bool) {
        match drag {
            Drag::None | Drag::Pan => {}
            Drag::Move { .. } => {
                if self.snap {
                    for id in &self.selection {
                        if let Some(s) = self.doc.shape_mut(*id) {
                            s.pos = [snap_value(s.pos[0], true), snap_value(s.pos[1], true)];
                        }
                    }
                }
            }
            Drag::Resize { id, .. } => {
                if let Some(s) = self.doc.shape_mut(id) {
                    if self.snap {
                        s.pos = [snap_value(s.pos[0], true), snap_value(s.pos[1], true)];
                        s.size = [
                            snap_value(s.size[0], true).max(10.0),
                            snap_value(s.size[1], true).max(10.0),
                        ];
                    }
                }
            }
            Drag::Marquee { start, current } => {
                let area = Rect::from_two_pos(start, current);
                if !shift {
                    self.selection.clear();
                }
                for s in &self.doc.shapes {
                    if area.intersects(shape_rect(s)) && !self.selection.contains(&s.id) {
                        self.selection.push(s.id);
                    }
                }
            }
            Drag::Create {
                kind,
                start,
                current,
            } => {
                let r = Rect::from_two_pos(start, current);
                let r = if r.width() < 8.0 && r.height() < 8.0 {
                    Rect::from_center_size(start, pos(kind.default_size()).to_vec2())
                } else {
                    r
                };
                self.create_shape(kind, r);
            }
            Drag::Connect { from, current } => {
                if let Some(to) = self.doc.hit_test(arr(current)) {
                    if to != from {
                        self.checkpoint();
                        if let Some(c) = self.doc.add_connector(from, to) {
                            self.selection.clear();
                            self.selected_connector = Some(c);
                        }
                    }
                }
            }
        }
    }

    fn create_shape(&mut self, kind: ShapeKind, r: Rect) {
        let min = [
            snap_value(r.min.x, self.snap),
            snap_value(r.min.y, self.snap),
        ];
        let size = [
            snap_value(r.width(), self.snap).max(20.0),
            snap_value(r.height(), self.snap).max(20.0),
        ];
        self.checkpoint();
        let id = self.doc.add_shape(kind, min, size);
        self.select_only(id);
        self.tool = Tool::Select;
        if kind == ShapeKind::Text {
            self.editing = Some(id);
            self.edit_needs_focus = true;
        }
    }

    fn click(&mut self, w: Pos2, shift: bool) {
        match self.tool {
            Tool::Select => {
                if let Some(id) = self.doc.hit_test(arr(w)) {
                    self.selected_connector = None;
                    if shift {
                        if let Some(i) = self.selection.iter().position(|x| *x == id) {
                            self.selection.remove(i);
                        } else {
                            self.selection.push(id);
                        }
                    } else {
                        self.selection = vec![id];
                    }
                } else if let Some(c) = self.doc.hit_connector(arr(w), 6.0 / self.camera.zoom) {
                    self.selection.clear();
                    self.selected_connector = Some(c);
                } else if !shift {
                    self.clear_selection();
                }
            }
            Tool::Shape(kind) => {
                let r = Rect::from_center_size(w, pos(kind.default_size()).to_vec2());
                self.create_shape(kind, r);
            }
            Tool::Connector => {}
        }
    }

    fn cursor_for(&self, ui: &egui::Ui, response: &egui::Response) -> Option<egui::CursorIcon> {
        use egui::CursorIcon;
        match self.drag {
            Drag::Pan => return Some(CursorIcon::Grabbing),
            Drag::Move { .. } => return Some(CursorIcon::Move),
            Drag::Resize { .. } => return Some(CursorIcon::ResizeNwSe),
            _ => {}
        }
        if !response.hovered() {
            return None;
        }
        if ui.input(|i| i.key_down(Key::Space)) {
            return Some(CursorIcon::Grab);
        }
        let w = self.camera.s2w(response.hover_pos()?);
        match self.tool {
            Tool::Shape(_) => Some(CursorIcon::Crosshair),
            Tool::Connector => Some(if self.doc.hit_test(arr(w)).is_some() {
                CursorIcon::Crosshair
            } else {
                CursorIcon::NotAllowed
            }),
            Tool::Select => {
                if self.handle_at(w).is_some() {
                    Some(CursorIcon::ResizeNwSe)
                } else if self.doc.hit_test(arr(w)).is_some() {
                    Some(CursorIcon::Move)
                } else {
                    None
                }
            }
        }
    }

    // ---------------------------------------------------------------- dibujo

    fn paint_grid(&self, painter: &egui::Painter) {
        let mut step = GRID;
        while step * self.camera.zoom < 10.0 {
            step *= 5.0;
        }
        let view = self.camera.rect_s2w(self.camera.viewport);
        let stroke = Stroke::new(1.0_f32, GRID_COLOR);
        let strong = Stroke::new(1.0_f32, GRID_STRONG);

        let mut x = (view.min.x / step).floor() * step;
        while x <= view.max.x {
            let sx = self.camera.w2s(Pos2::new(x, 0.0)).x;
            let s = if ((x / step).round() as i64) % 5 == 0 {
                strong
            } else {
                stroke
            };
            painter.vline(sx, self.camera.viewport.y_range(), s);
            x += step;
        }
        let mut y = (view.min.y / step).floor() * step;
        while y <= view.max.y {
            let sy = self.camera.w2s(Pos2::new(0.0, y)).y;
            let s = if ((y / step).round() as i64) % 5 == 0 {
                strong
            } else {
                stroke
            };
            painter.hline(self.camera.viewport.x_range(), sy, s);
            y += step;
        }
    }

    fn paint_document(&self, painter: &egui::Painter) {
        let cam = &self.camera;
        for c in &self.doc.connectors {
            let Some((a, b)) = self.doc.connector_endpoints(c) else {
                continue;
            };
            let (a, b) = (cam.w2s(pos(a)), cam.w2s(pos(b)));
            if self.selected_connector == Some(c.id) {
                painter.line_segment(
                    [a, b],
                    Stroke::new((c.width + 6.0) * cam.zoom, ACCENT.gamma_multiply(0.35)),
                );
            }
            let stroke = Stroke::new(c.width * cam.zoom, color(c.color));
            let head = (8.0 + c.width * 2.0) * cam.zoom;
            let dir = (b - a).normalized();
            let tail_end = if c.end == ArrowHead::Arrow {
                b - dir * head * 0.9
            } else {
                b
            };
            painter.line_segment([a, tail_end], stroke);
            if c.end == ArrowHead::Arrow && (b - a).length() > head {
                let perp = Vec2::new(-dir.y, dir.x);
                let base = b - dir * head;
                painter.add(egui::Shape::convex_polygon(
                    vec![b, base + perp * head * 0.5, base - perp * head * 0.5],
                    color(c.color),
                    Stroke::NONE,
                ));
            }
            if !c.label.is_empty() {
                let mid = a + (b - a) / 2.0;
                let galley = painter.layout_no_wrap(
                    c.label.clone(),
                    FontId::proportional(13.0 * cam.zoom),
                    color(c.color),
                );
                let rect = Rect::from_center_size(mid, galley.size()).expand(3.0 * cam.zoom);
                painter.rect_filled(rect, 3.0, CANVAS_BG);
                painter.galley(
                    rect.min + Vec2::splat(3.0 * cam.zoom),
                    galley,
                    color(c.color),
                );
            }
        }

        for s in &self.doc.shapes {
            self.paint_shape(painter, s);
        }
    }

    fn paint_shape(&self, painter: &egui::Painter, s: &Shape) {
        let cam = &self.camera;
        let r = cam.rect_w2s(shape_rect(s));
        if !r.intersects(cam.viewport) {
            return;
        }
        let fill = color(s.fill);
        let stroke = Stroke::new(s.stroke_width * cam.zoom, color(s.stroke));
        match s.kind {
            ShapeKind::Rectangle => {
                painter.rect(r, CornerRadius::ZERO, fill, stroke, StrokeKind::Middle);
            }
            ShapeKind::RoundedRect => {
                let radius = (12.0 * cam.zoom).clamp(0.0, 255.0) as u8;
                painter.rect(
                    r,
                    CornerRadius::same(radius),
                    fill,
                    stroke,
                    StrokeKind::Middle,
                );
            }
            ShapeKind::Ellipse => {
                let radius = r.size() / 2.0;
                painter.add(egui::Shape::ellipse_filled(r.center(), radius, fill));
                painter.add(egui::Shape::ellipse_stroke(r.center(), radius, stroke));
            }
            ShapeKind::Diamond => {
                let pts = vec![
                    r.center_top(),
                    r.right_center(),
                    r.center_bottom(),
                    r.left_center(),
                ];
                painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
            }
            ShapeKind::Text => {}
        }

        let font_px = s.font_size * cam.zoom;
        if !s.text.is_empty() && self.editing != Some(s.id) && font_px >= 3.0 {
            let wrap = (r.width() - 8.0 * cam.zoom).max(1.0);
            let galley = painter.layout(
                s.text.clone(),
                FontId::proportional(font_px),
                color(s.text_color),
                wrap,
            );
            let p = r.center() - galley.size() / 2.0;
            let clip = painter.with_clip_rect(r.expand(2.0).intersect(painter.clip_rect()));
            clip.galley(p, galley, color(s.text_color));
        }
    }

    fn paint_overlays(&self, painter: &egui::Painter) {
        let cam = &self.camera;
        for id in &self.selection {
            if let Some(s) = self.doc.shape(*id) {
                let r = cam.rect_w2s(shape_rect(s)).expand(3.0);
                painter.rect_stroke(r, 2.0, Stroke::new(1.5_f32, ACCENT), StrokeKind::Outside);
            }
        }
        if let [id] = self.selection[..] {
            if let Some(s) = self.doc.shape(id) {
                let r = cam.rect_w2s(shape_rect(s));
                for c in [
                    r.left_top(),
                    r.right_top(),
                    r.left_bottom(),
                    r.right_bottom(),
                ] {
                    let h = Rect::from_center_size(c, Vec2::splat(HANDLE_PX * 1.3));
                    painter.rect(
                        h,
                        1.0,
                        Color32::WHITE,
                        Stroke::new(1.5_f32, ACCENT),
                        StrokeKind::Middle,
                    );
                }
            }
        }

        let dashed = Stroke::new(1.5_f32, ACCENT);
        match &self.drag {
            Drag::Marquee { start, current } => {
                let r = cam.rect_w2s(Rect::from_two_pos(*start, *current));
                painter.rect(
                    r,
                    0.0,
                    ACCENT.gamma_multiply(0.08),
                    Stroke::new(1.0_f32, ACCENT),
                    StrokeKind::Middle,
                );
            }
            Drag::Create { start, current, .. } => {
                let r = cam.rect_w2s(Rect::from_two_pos(*start, *current));
                painter.rect_stroke(r, 0.0, dashed, StrokeKind::Middle);
            }
            Drag::Connect { from, current } => {
                if let Some(s) = self.doc.shape(*from) {
                    let a = cam.w2s(pos(s.boundary_toward(arr(*current))));
                    let b = cam.w2s(*current);
                    painter.extend(egui::Shape::dashed_line(&[a, b], dashed, 6.0, 4.0));
                    if let Some(target) = self
                        .doc
                        .hit_test(arr(*current))
                        .and_then(|id| self.doc.shape(id))
                    {
                        if target.id != *from {
                            let r = cam.rect_w2s(shape_rect(target)).expand(4.0);
                            painter.rect_stroke(r, 4.0, dashed, StrokeKind::Outside);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn text_editor(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.editing else {
            return;
        };
        let zoom = self.camera.zoom;
        let rect = match self.doc.shape(id) {
            Some(s) => self.camera.rect_w2s(shape_rect(s)).shrink(4.0),
            None => {
                self.editing = None;
                return;
            }
        };
        let Some(s) = self.doc.shape_mut(id) else {
            return;
        };
        let font = FontId::proportional((s.font_size * zoom).max(8.0));
        let edit = egui::TextEdit::multiline(&mut s.text)
            .font(font)
            .text_color(color(s.text_color))
            .horizontal_align(egui::Align::Center)
            .frame(false)
            .background_color(Color32::from_white_alpha(200))
            .desired_width(rect.width());
        let resp = ui.put(rect, edit);
        if self.edit_needs_focus {
            resp.request_focus();
            self.edit_needs_focus = false;
        } else if resp.lost_focus() {
            self.editing = None;
        }
    }
}

fn color_button(ui: &mut egui::Ui, c: &mut Rgba) -> bool {
    let mut c32 = color(*c);
    let changed = ui.color_edit_button_srgba(&mut c32).changed();
    if changed {
        *c = rgba(c32);
    }
    changed
}

/// Diagrama de bienvenida para el primer arranque.
fn sample_document() -> Document {
    let mut doc = Document::default();
    let start = doc.add_shape(ShapeKind::RoundedRect, [0.0, 0.0], [160.0, 70.0]);
    let decide = doc.add_shape(ShapeKind::Diamond, [-10.0, 140.0], [180.0, 110.0]);
    let yes = doc.add_shape(ShapeKind::Rectangle, [-180.0, 320.0], [160.0, 70.0]);
    let no = doc.add_shape(ShapeKind::Ellipse, [180.0, 320.0], [160.0, 70.0]);
    for (id, text, fill) in [
        (start, "Inicio", Rgba([222, 236, 255, 255])),
        (decide, "¿Funciona?", Rgba([255, 244, 214, 255])),
        (yes, "Seguir dibujando", Rgba([221, 245, 228, 255])),
        (no, "Ajustar y probar", Rgba([252, 226, 226, 255])),
    ] {
        if let Some(s) = doc.shape_mut(id) {
            s.text = text.into();
            s.fill = fill;
        }
    }
    doc.add_connector(start, decide);
    if let Some(c) = doc.add_connector(decide, yes) {
        if let Some(c) = doc.connector_mut(c) {
            c.label = "sí".into();
        }
    }
    if let Some(c) = doc.add_connector(decide, no) {
        if let Some(c) = doc.connector_mut(c) {
            c.label = "no".into();
        }
    }
    doc
}

impl eframe::App for DiagramApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.shortcuts(ctx);
        self.top_bar(ctx);
        self.status_bar(ctx);
        self.properties_panel(ctx);
        self.json_window(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(CANVAS_BG))
            .show(ctx, |ui| self.canvas(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Ok(json) = self.doc.to_json() {
            storage.set_string(STORAGE_KEY, json);
        }
    }
}
