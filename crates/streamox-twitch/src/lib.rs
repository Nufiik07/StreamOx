//! Twitch IRC-over-WebSocket client & Helix channel/moderation API helpers.

mod client;
pub mod helix;
pub mod parser;

pub use client::{spawn_twitch_client, TwitchClientConfig, TwitchClientHandle};
pub use helix::{
    moderate_chat, parse_tags, search_categories, update_channel_info, ChannelUpdateRequest,
    ModerationRequest,
};
