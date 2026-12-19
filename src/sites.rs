pub mod nekosmoe;
pub mod nekosbest;
pub mod waifuim;
pub mod konachan;

use std::time::Instant;
use serde::{Deserialize, Serialize};
use bytes::Bytes;
use strum_macros::{Display as EnumDisplay, EnumIter};

use crate::{
    error::FetchResult, fetcher::Fetcher, sites::{
        konachan::Konachan, nekosbest::NekosBest, nekosmoe::NekosMoe, waifuim::WaifuIm,
    }
};


/// An enum just for the name of the websites, without holding any value
///
/// Can be used for listing or easier matching
///
/// Implements EnumIter and EnumDisplay from strum
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, Hash, EnumDisplay, Serialize, Deserialize)]
pub enum Sites {
    NekosMoe,
    NekosBest,
    WaifuIm,
    Konachan,
}

impl Sites {
    pub fn name(&self) -> &'static str {
        match self {
            Self::NekosMoe => "Nekos.moe",
            Self::NekosBest => "Nekos.best",
            Self::WaifuIm => "Waifu.im",
            Self::Konachan => "Konachan",
        }
    }

    /// Create a a new instance of [`Site`], corresponding to the value of [`Sites`]
    pub fn site(&self, fetcher: Fetcher) -> Site {
        match self {
            Sites::NekosMoe  => Site::NekosMoe( NekosMoe::new(fetcher) ),
            Sites::NekosBest => Site::NekosBest( NekosBest::new(fetcher) ),
            Sites::WaifuIm   => Site::WaifuIm( WaifuIm::new(fetcher) ),
            Sites::Konachan  => Site::Konachan( Konachan::new(fetcher) ),
        }
    }

    pub fn icon(&self) -> &'static [u8] {
        match self {
            Self::NekosMoe => nekosmoe::NEKOSMOE_ICON,
            Self::NekosBest => nekosbest::NEKOSBEST_ICON,
            Self::WaifuIm => waifuim::WAIFUIM_ICON,
            Self::Konachan => konachan::KONACHAN_ICON,
        }
    }
}


/// An enum for holding a specific site
#[derive(Debug, Clone)]
pub enum Site {
    NekosMoe(NekosMoe),
    NekosBest(NekosBest),
    WaifuIm(WaifuIm),
    Konachan(Konachan),
}


// Some general functions to make coding easier
impl Site {
    pub fn into_sites(&self) -> Sites {
        self.into()
    }

    pub fn icon(&self) -> &'static [u8] {
        match self {
            Self::NekosMoe(site) => site.icon(),
            Self::NekosBest(site) => site.icon(),
            Self::WaifuIm(site) => site.icon(),
            Self::Konachan(site) => site.icon(),
        }
    }

    pub fn get_ratelimit_remaining(&self) -> u16 {
        match self {
            Self::NekosMoe(site) => site.ratelimit_remaining,
            Self::NekosBest(site) => site.ratelimit_remaining,
            Self::WaifuIm(site) => site.ratelimit_remaining,
            Self::Konachan(site) => site.ratelimit_remaining,
        }
    }

    pub fn get_ratelimit_reset(&self) -> Option<Instant> {
        match self {
            Self::NekosMoe(site) => site.ratelimit_reset,
            Self::NekosBest(site) => site.ratelimit_reset,
            Self::WaifuIm(site) => site.ratelimit_reset,
            Self::Konachan(site) => site.ratelimit_reset,
        }
    }

    pub async fn is_available(&self) -> FetchResult<bool> {
        match self {
            Self::NekosMoe(site) => site.is_available().await,
            Self::NekosBest(site) => site.is_available().await,
            Self::WaifuIm(site) => site.is_available().await,
            Self::Konachan(_site) => todo!(),
        }
    }

    pub async fn get_random_posts(&mut self, count: u16, nsfw: Option<bool>) -> FetchResult<Posts> {
        match self {
            Self::NekosMoe(site) => site.get_random_posts(count, nsfw).await.map(Into::into),
            Self::NekosBest(site) => site.get_random_posts(count).await.map(|(posts, _)| posts.into()),
            Self::WaifuIm(site) => site.get_random_posts(count, nsfw).await.map(Into::into),
            Self::Konachan(site) => site.get_random_posts(count, None).await.map(Into::into)
        }
    }

    pub async fn get_random_image(&mut self, nsfw: Option<bool>) -> FetchResult<Bytes> {
        match self {
            Self::NekosMoe(site) => site.get_random_image(nsfw).await,
            Self::NekosBest(site) => site.get_random_image().await.map(|i| i.0), // throw away the category chosen
            Self::WaifuIm(site) => site.get_random_image(nsfw).await,
            Self::Konachan(site) => site.get_random_image(None).await,
        }
    }
}

impl Into<Sites> for &Site {
    fn into(self) -> Sites {
        match self {
            Site::NekosMoe(_) => Sites::NekosMoe,
            Site::NekosBest(_) => Sites::NekosBest,
            Site::WaifuIm(_) => Sites::WaifuIm,
            Site::Konachan(_) => Sites::Konachan,
        }
    }
}


/// The general rating categories that booru sites use
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, Hash, EnumDisplay, Serialize, Deserialize)]
#[strum(serialize_all = "lowercase")]
pub enum Rating {
    General,
    Sensitive,
    Questionable,
    Explicit,
}

impl Rating {
    /// Converts a boolean value to a Rating
    ///
    /// true is nsfw (explicit), false is sfw (general)
    pub fn from_bool(is_nsfw: bool) -> Rating {
        match is_nsfw {
            false => Rating::General,
            true => Rating::Explicit,
        }
    }

    /// Return the shortened version of the rating (eg. safe -> s)
    pub fn short(&self) -> String {
        match self {
            Rating::General => "g",
            Rating::Sensitive => "s",
            Rating::Questionable => "q",
            Rating::Explicit => "e",
        }.to_string()
    }
}

/// Only sfw and nsfw
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, Hash, EnumDisplay, Serialize, Deserialize)]
#[strum(serialize_all = "lowercase")]
pub enum SimpleRating {
    Sfw,
    Nsfw,
}

impl From<Rating> for SimpleRating {
    fn from(value: Rating) -> Self {
        match value {
            Rating::General |
            Rating::Sensitive => SimpleRating::Sfw,
            Rating::Questionable |
            Rating::Explicit => SimpleRating::Nsfw
        }
    }
}

impl From<SimpleRating> for Rating {
    fn from(value: SimpleRating) -> Self {
        match value {
            SimpleRating::Sfw => Rating::General,
            SimpleRating::Nsfw => Rating::Explicit
        }
    }
}


/// A general post response type
///
/// Site responses will implement From to this struct
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub id: String,
    pub image_url: String,
    pub rating: Rating,
    pub image_source: Option<String>,
    pub artist_name: Option<String>,
}

pub type Posts = Vec<Post>;




// leftover ----------------------------------------
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct Rule34Post {
    pub preview_url: String,
    pub sample_url: String,
    pub file_url: String,
    pub directory: u32,
    pub hash: String,
    pub width: u32,
    pub height: u32,
    pub id: u32,
    pub image: String,
    pub change: u32,
    pub owner: String,
    pub parent_id: u32,
    pub rating: String,
    pub sample: bool,
    pub sample_height: u32,
    pub sample_width: u32,
    pub score: u32,
    pub tags: String,
    pub source: String,
    pub status: String,
    pub has_notes: bool,
    pub comment_count: u32,
}
#[allow(dead_code)]
type Rule34Response = Vec<Rule34Post>;