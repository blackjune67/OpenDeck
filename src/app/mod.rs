//! 상태 전이와 사용자 의도. 입력을 받아 상태를 바꾸고 [`Intent`]를 만든다.
//! 외부 명령 실행과 기기 쓰기는 런타임이 맡는다.

mod home_press;
mod input;
mod intent;
pub mod navigation;
mod page;
mod state;
mod update;
mod view;

#[cfg(test)]
mod tests;

pub use input::Binding;
pub use intent::{Feed, Intent};
pub use navigation::{HOME_DEFAULT, HOME_ITEMS, RETIRED_HOME_ITEMS};
pub use page::Page;
pub use state::App;
pub use update::{Followup, Update};
pub use view::View;
