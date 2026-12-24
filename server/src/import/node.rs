/// No statement nests deeper, and dropping the elements takes a step on the
/// stack for each.
pub const DEEPEST: usize = 64;

/// An element of a statement in XML or something close to it.
#[derive(Default)]
pub struct Node {
    pub name: String,
    pub text: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    pub fn at(&self, path: &str) -> Option<&Node> {
        path.split('/').try_fold(self, |node, name| node.children.iter().find(|c| c.name == name))
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.at(path).map(|n| n.text.trim()).filter(|t| !t.is_empty())
    }

    /// Every element of these names, however deep it lies.
    pub fn within<'a>(&'a self, names: &[&str], found: &mut Vec<&'a Node>) {
        for child in &self.children {
            if names.contains(&child.name.as_str()) {
                found.push(child);
            } else {
                child.within(names, found);
            }
        }
    }
}
