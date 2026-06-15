#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ExtensionPoint {
    Mcp,
    Skill,
    Memory,
    Provider,
}

#[derive(Clone, Debug, Default)]
pub struct ExtensionRegistry {
    planned: Vec<ExtensionPoint>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reserve(&mut self, point: ExtensionPoint) {
        if !self.planned.contains(&point) {
            self.planned.push(point);
        }
    }

    pub fn planned(&self) -> &[ExtensionPoint] {
        &self.planned
    }
}
