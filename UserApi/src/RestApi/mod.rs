pub mod ApiDef;
pub mod UiApi;

custom_derive! {
    #[derive(Debug, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum UriQueryKey {
        PId = 0x1,
        FId = 0x2,
        Table = 0x3,
        Template = 0x4
    }
}
