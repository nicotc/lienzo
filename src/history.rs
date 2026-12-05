//! Deshacer/rehacer basado en instantáneas del documento.

use crate::model::Document;

const LIMIT: usize = 200;

#[derive(Default)]
pub struct History {
    undo: Vec<Document>,
    redo: Vec<Document>,
}

impl History {
    /// Guarda el estado *anterior* a un cambio.
    pub fn push(&mut self, before: Document) {
        if self.undo.last() == Some(&before) {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: &mut Document) -> bool {
        match self.undo.pop() {
            Some(prev) => {
                self.redo.push(std::mem::replace(current, prev));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self, current: &mut Document) -> bool {
        match self.redo.pop() {
            Some(next) => {
                self.undo.push(std::mem::replace(current, next));
                true
            }
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ShapeKind;

    #[test]
    fn undo_redo_cycle() {
        let mut h = History::default();
        let mut doc = Document::default();

        h.push(doc.clone());
        doc.add_shape(ShapeKind::Rectangle, [0.0, 0.0], [10.0, 10.0]);
        assert_eq!(doc.shapes.len(), 1);

        assert!(h.undo(&mut doc));
        assert!(doc.shapes.is_empty());
        assert!(h.redo(&mut doc));
        assert_eq!(doc.shapes.len(), 1);
        assert!(!h.redo(&mut doc));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let mut doc = Document::default();
        h.push(doc.clone());
        doc.add_shape(ShapeKind::Ellipse, [0.0, 0.0], [10.0, 10.0]);
        h.undo(&mut doc);
        h.push(doc.clone());
        doc.add_shape(ShapeKind::Diamond, [0.0, 0.0], [10.0, 10.0]);
        assert!(!h.can_redo());
    }
}
