// ----- Waifu.im -----
// Community maintained version
#![warn(unused)]
use std::time::{Duration, Instant};
use bytes::Bytes;
use serde::{Deserialize, Serialize};

use crate::error::FetchError::{self, RateLimitError};
use crate::sites::{Post, Posts, Rating, Site};
use crate::{error::FetchResult, fetcher::Fetcher};


pub static WAIFUIM_ICON: &[u8] = include_bytes!("../../assets/waifuim.png");

static RANDOM_URL: &'static str = "https://api.marek-server.com/images";
static TEST_URL: &'static str = "https://api.marek-server.com/";


/// Waifu.im is website that has thousands of categorized anime illustrations
#[derive(Debug, Clone)]
pub struct WaifuIm {
    pub name: &'static str,
    fetcher: Fetcher,
    // ratelimit is 20/s
    pub ratelimit_remaining: u16,
    pub ratelimit_reset: Option<Instant>,
}

impl std::fmt::Display for WaifuIm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}


impl WaifuIm {
    /// Create a new instance of this site
    pub fn new(fetcher: Fetcher) -> Self {
        WaifuIm {
            name: "Waifu.im",
            fetcher,
            ratelimit_remaining: 20,
            ratelimit_reset: None,
        }
    }

    pub fn icon(&self) -> &'static [u8] { WAIFUIM_ICON }

    /// Get the corresponding value of [`Site`], consuming self
    pub fn into_site(self) -> Site { Site::WaifuIm(self) }

    /// Checks if the site's API is available
    pub async fn is_available(&self) -> FetchResult<bool> {
        let fetcher = &self.fetcher;

        let response = fetcher.fetch_url(TEST_URL).await?;

        Ok(response.status().is_success())
    }



    /// Get a number of random posts from a specific category (max 100)
    ///
    /// Leaving nsfw as None will return both sfw and nsfw images
    pub async fn get_random_posts(&mut self, count: u16, nsfw: Option<bool>) -> FetchResult<WaifuImResponse> {
        if self.ratelimit_remaining == 0 { return Err(RateLimitError); }
        if count > 100 { return Err(FetchError::InvalidArgumentError("Count is more than allowed.")); }

        let fetcher = &self.fetcher;

        let nsfw_param = if let Some(nsfw) = nsfw.map(|v| v.to_string()) {
            let mut chars = nsfw.chars();
            let capitalized = chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default();

            &format!("&IsNsfw={}", capitalized)
        } else {
            "&IsNsfw=All"
        };
        let url = format!("{}?PageSize={count}{}", RANDOM_URL, nsfw_param);
        let res = fetcher.fetch_url(&url).await?;

        let current = Instant::now();
        if let Some(ratelimit_reset) = self.ratelimit_reset {
            if ratelimit_reset < current {
                self.ratelimit_reset = Some(current + Duration::from_secs(1));
                self.ratelimit_remaining = 20;
            } else {
                self.ratelimit_remaining -= 1;
            }
        } else {
            self.ratelimit_reset = Some(current + Duration::from_secs(1));
            self.ratelimit_remaining = 20;
        }

        // Convert the site's response to the struct
        let nekos_response = res.json::<WaifuImResponse>().await?;

        Ok(nekos_response)
    }

    /// Fetch the image from an already requested post
    pub async fn get_image_from_post(&self, post: &WaifuImPost) -> FetchResult<Bytes> {
        let fetcher = &self.fetcher;

        let bytes = fetcher.fetch_image(&post.url).await?;

        Ok(bytes)
    }

    /// Get a random image
    ///
    /// Leaving nsfw as None will return both sfw and nsfw images
    pub async fn get_random_image(&mut self, nsfw: Option<bool>) -> FetchResult<Bytes> {
        let posts = self.get_random_posts(1, nsfw).await?;
        let post = &posts.items[0];

        let image = self.get_image_from_post(post).await?;

        Ok(image)
    }
}



//--- Response formats ---
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaifuImTag {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaifuImArtist {
    pub id: u64,
    pub name: String,
    pub patreon: Option<String>,
    pub pixiv: Option<String>,
    pub twitter: Option<String>,
    #[serde(rename = "devianArt")]
    pub deviantart: Option<String>,
}

/// The structure of a post for WaifuIm
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaifuImPost {
    pub id: u64,
    pub extension: String,
    pub source: Option<String>,
    pub artists: Vec<WaifuImArtist>,
    #[serde(rename = "isNsfw")]
    pub is_nsfw: bool,
    #[serde(rename = "isAnimated")]
    pub is_animated: bool,
    pub width: u64,
    pub height: u64,
    pub url: String,
    pub tags: Vec<WaifuImTag>,
}

/// The structure that the API of the site will return
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaifuImResponse {
    pub items: Vec<WaifuImPost>,
    #[serde(rename = "pageNumber")]
    pub page_number: u64,
    #[serde(rename = "totalPages")]
    pub total_pages: u64,
    #[serde(rename = "totalCount")]
    pub total_count: u64,
    #[serde(rename = "hasPreviousPage")]
    pub has_previous_page: bool,
    #[serde(rename = "hasNextPage")]
    pub has_next_page: bool,
}


// Implement into generic post
impl From<WaifuImPost> for Post {
    fn from(post: WaifuImPost) -> Post {
        Post {
            id: post.id.to_string(),
            image_url: post.url,
            rating: Rating::from_bool(post.is_nsfw),
            image_source: post.source,
            artist_name: if post.artists.len() == 0 { None }
                         else { Some(post.artists[0].name.clone()) },
        }
    }
}

impl From<WaifuImResponse> for Posts {
    fn from(response: WaifuImResponse) -> Posts {
        response.items.into_iter().map(Into::into).collect()
    }
}
