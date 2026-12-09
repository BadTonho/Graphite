//! The folders served by extension file system providers, listed below the workspace tree in the
//! explorer. They share the row geometry and scrolling of the tree: virtual row `k` is row
//! `tree.rows.len() + k`.

use super::*;

impl App {
    /// Activates virtual explorer row `index` (counted from the first virtual row).
    pub(crate) fn activate_virtual_explorer_row(&mut self, index: usize) -> bool {
        let Some(row) = self.virtual_explorer_rows().into_iter().nth(index) else {
            return false;
        };
        self.activate_virtual_row(&row);
        true
    }

    /// The number of rows the explorer lists, tree rows and virtual rows together.
    pub(crate) fn explorer_row_count(&self) -> usize {
        self.tree.rows.len() + self.virtual_explorer_rows().len()
    }
}
