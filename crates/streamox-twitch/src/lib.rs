// Copyright (c) 2026 StreamOx Studio (Nufiiik) — Licensed under AGPL-3.0-only
// SPDX-License-Identifier: AGPL-3.0-only

//! Twitch IRC-over-WebSocket client & Helix channel/moderation API helpers.

mod client;
pub mod helix;
pub mod parser;

pub use client::{spawn_twitch_client, TwitchClientConfig, TwitchClientHandle};
pub use helix::{
    moderate_chat, parse_tags, search_categories, update_channel_info, ChannelUpdateRequest,
    ModerationRequest,
};
