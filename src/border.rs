//! Border styles and the characters they are made of.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Border {
    /// No frame and no padding. Called `none` by users.
    #[value(name = "none", alias = "o", alias = "off")]
    #[serde(rename = "none", alias = "o", alias = "off")]
    Off,
    /// A frame of spaces.
    #[value(alias = "h")]
    #[serde(alias = "h")]
    Hidden,
    #[value(alias = "n")]
    #[serde(alias = "n")]
    Normal,
    #[default]
    #[value(alias = "r")]
    #[serde(alias = "r")]
    Rounded,
    #[value(alias = "t")]
    #[serde(alias = "t")]
    Thick,
    #[value(alias = "d")]
    #[serde(alias = "d")]
    Double,
    #[value(alias = "a")]
    #[serde(alias = "a")]
    Ascii,
}

pub struct BorderChars {
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
    pub horizontal: char,
    pub vertical: char,
}

impl BorderChars {
    /// In the order: the four corners, horizontal, vertical.
    fn new(chars: [char; 6]) -> Self {
        let [
            top_left,
            top_right,
            bottom_left,
            bottom_right,
            horizontal,
            vertical,
        ] = chars;
        Self {
            top_left,
            top_right,
            bottom_left,
            bottom_right,
            horizontal,
            vertical,
        }
    }
}

impl Border {
    /// `None` if there is no frame.
    pub fn chars(self) -> Option<BorderChars> {
        let chars = match self {
            Border::Off => return None,
            Border::Hidden => [' '; 6],
            Border::Normal => ['┌', '┐', '└', '┘', '─', '│'],
            Border::Rounded => ['╭', '╮', '╰', '╯', '─', '│'],
            Border::Thick => ['┏', '┓', '┗', '┛', '━', '┃'],
            Border::Double => ['╔', '╗', '╚', '╝', '═', '║'],
            Border::Ascii => ['+', '+', '+', '+', '-', '|'],
        };
        Some(BorderChars::new(chars))
    }

    /// Columns taken by the frame and its padding.
    pub fn frame_width(self) -> usize {
        match self {
            Border::Off => 0,
            _ => 4,
        }
    }
}
