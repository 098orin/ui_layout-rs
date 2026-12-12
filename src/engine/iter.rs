use super::*;

pub(crate) struct LayoutItems<'a> {
    children: &'a [LayoutChild],
    index: usize,
}

impl<'a> LayoutItems<'a> {
    pub(crate) fn new(children: &'a [LayoutChild]) -> Self {
        Self { children, index: 0 }
    }
}

impl<'a> Iterator for LayoutItems<'a> {
    type Item = LayoutItem;

    fn next(&mut self) -> Option<Self::Item> {
        let i = self.index;
        if i >= self.children.len() {
            return None;
        }
        match &self.children[i] {
            LayoutChild::Node(_) => {
                self.index = i + 1;
                Some(LayoutItem::Node(i))
            }
            LayoutChild::Fragment(_) => {
                let start = i;
                let mut end = i + 1;
                while end < self.children.len()
                    && matches!(self.children[end], LayoutChild::Fragment(_))
                {
                    end += 1;
                }
                self.index = end;
                Some(LayoutItem::Fragments(start, end))
            }
            LayoutChild::Custom(_) => {
                self.index = i + 1;
                Some(LayoutItem::Custom(i))
            }
        }
    }
}
