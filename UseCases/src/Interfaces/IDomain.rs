use super::IPlugin::IPlugin;

pub trait IDomain: IPlugin + Send + Sync {
    fn isLoaded(&self) -> bool {
        false
    }
}
