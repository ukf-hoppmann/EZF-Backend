use std::any::Any;

pub trait IDynamic {
    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;

    fn convert(&self) -> &dyn Any {
        self.as_any()
    }

    fn convert_mut(&mut self) -> &mut dyn Any {
        self.as_any_mut()
    }
}
