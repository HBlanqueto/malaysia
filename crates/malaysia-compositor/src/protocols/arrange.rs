use smithay::reexports::wayland_server::{Client, DataInit, DisplayHandle, New, WEnum};
use smithay::wayland::{Dispatch2, GlobalDispatch2};

use limitless::server::arrange::limitless_arrange_v1::limitless_arrange_v1::{
    self, Layout, LimitlessArrangeV1,
};

use crate::protocols::sibling;
use crate::state::State;
use crate::windows::tiling::{BOTTOM_TOP, LEFT_RIGHT, QUARTERS, RIGHT_LEFT, TOP_BOTTOM, Tile};
use crate::workspaces::desktops::Direction;

pub const VERSION: u32 = 1;

pub struct Arrange;

impl GlobalDispatch2<LimitlessArrangeV1, State> for Arrange {
    fn bind(
        &self,
        _state: &mut State,
        handle: &DisplayHandle,
        client: &Client,
        resource: New<LimitlessArrangeV1>,
        data_init: &mut DataInit<'_, State>,
    ) {
        if !sibling::runs_sibling(client, handle, "malaysia-shell") {
            data_init.post_error(resource, 0u32, "limitless_arrange_v1 is private");
            return;
        }
        data_init.init(resource, Arrange);
    }
}

impl Dispatch2<LimitlessArrangeV1, State> for Arrange {
    fn request(
        &self,
        state: &mut State,
        _client: &Client,
        _resource: &LimitlessArrangeV1,
        request: limitless_arrange_v1::Request,
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, State>,
    ) {
        if let limitless_arrange_v1::Request::Arrange {
            layout: WEnum::Value(layout),
        } = request
        {
            state.arrange(layout);
        }
    }
}

impl State {
    fn arrange(&mut self, layout: Layout) {
        let tile = match layout {
            Layout::Fill => Tile::Fill,
            Layout::Center => Tile::Center,
            Layout::Left => Tile::Left,
            Layout::Right => Tile::Right,
            Layout::Top => Tile::Top,
            Layout::Bottom => Tile::Bottom,
            Layout::TopLeft => Tile::TopLeft,
            Layout::TopRight => Tile::TopRight,
            Layout::BottomLeft => Tile::BottomLeft,
            Layout::BottomRight => Tile::BottomRight,
            Layout::LeftRight => return self.tile_together(LEFT_RIGHT),
            Layout::RightLeft => return self.tile_together(RIGHT_LEFT),
            Layout::TopBottom => return self.tile_together(TOP_BOTTOM),
            Layout::BottomTop => return self.tile_together(BOTTOM_TOP),
            Layout::Quarters => return self.tile_together(QUARTERS),
            Layout::Restore => return self.restore_tiled(),
            Layout::Zoom => return self.toggle_fill(),
            Layout::FullScreenLeft => return self.request_split(Direction::Left),
            Layout::FullScreenRight => return self.request_split(Direction::Right),
            _ => return,
        };
        self.tile(tile);
    }
}
