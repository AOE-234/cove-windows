use super::*;

impl ImageWindow {
    pub(super) fn on_toggle_panel(&mut self, panel: Panel) -> Task<Message> {
        let edits = matches!(panel, Panel::AdjustSize | Panel::AdjustColor);
        if edits && self.panel != Some(panel) && !self.editable() {
            return Task::none();
        }
        self.panel = if self.panel == Some(panel) {
            None
        } else {
            Some(panel)
        };
        match self.panel {
            Some(Panel::AdjustColor) => {
                self.color = self
                    .shown()
                    .and_then(|shown| shown.editor.as_ref())
                    .map_or_else(ColorAdjust::default, |editor| editor.stack.current_color());
                Task::none()
            }
            Some(Panel::AdjustSize) => {
                self.refresh_size_input();
                Task::none()
            }
            Some(Panel::Inspector) => self.refresh_inspector(),
            None => Task::none(),
        }
    }

    pub(super) fn refresh_size_input(&mut self) {
        if self.panel == Some(Panel::AdjustSize) {
            let (width, height) = self.items[self.current].size.unwrap_or_default();
            self.size_input = (width.to_string(), height.to_string());
        }
    }
}
