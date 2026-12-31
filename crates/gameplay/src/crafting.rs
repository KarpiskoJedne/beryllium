//! Crafting system.

#![warn(rust_2018_idioms)]

/// A crafting recipe.
#[derive(Debug, Clone)]
pub struct Recipe {
    pub input: Vec<(u32, u32)>,
    pub output: u32,
    pub output_count: u32,
}

/// Crafting system: manages recipes and crafting operations.
pub struct CraftingSystem {
    recipes: Vec<Recipe>,
}

impl Default for CraftingSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl CraftingSystem {
    pub fn new() -> Self {
        Self {
            recipes: Vec::new(),
        }
    }

    pub fn add_recipe(&mut self, recipe: Recipe) {
        self.recipes.push(recipe);
    }

    pub fn find_recipe(&self, inputs: &[(u32, u32)]) -> Option<&Recipe> {
        self.recipes.iter().find(|r| {
            r.input.len() == inputs.len()
                && r.input
                    .iter()
                    .zip(inputs)
                    .all(|((a_id, a_cnt), (b_id, b_cnt))| a_id == b_id && a_cnt <= b_cnt)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crafting_find_recipe() {
        let mut system = CraftingSystem::new();
        system.add_recipe(Recipe {
            input: vec![(1, 2)],
            output: 2,
            output_count: 1,
        });
        assert!(system.find_recipe(&[(1, 2)]).is_some());
        assert!(system.find_recipe(&[(1, 1)]).is_none());
    }
}
