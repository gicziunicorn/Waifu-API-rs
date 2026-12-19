// ----- Konachan.net -----
#![allow(unused)]
use std::time::{Duration, Instant};
use bytes::Bytes;
use serde::{Deserialize, Deserializer, Serialize};
use strum_macros::{Display as EnumDisplay, EnumIter};

use crate::error::FetchError::{self, RateLimitError};
use crate::sites::{Post, Posts, Rating, Site};
use crate::{error::FetchResult, fetcher::Fetcher};


pub static KONACHAN_ICON: &[u8] = include_bytes!("../../assets/konachan.png");

static RANDOM_URL: &'static str = "https://konachan.com/post.json?tags=order:random";
// static TEST_URL: &'static str = "";


/// Konachan is a website that has lots of anime illustrations and an engine built on moebooru
///
/// Supports tag searching like Danbooru
#[derive(Debug, Clone)]
pub struct Konachan {
    pub name: &'static str,
    fetcher: Fetcher,
    // Konachan doesn't have a ratelimit, but this implementation sets it to 5/s
    pub max_ratelimit: u16,
    pub ratelimit_remaining: u16,
    pub ratelimit_reset: Option<Instant>,
}

impl std::fmt::Display for Konachan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)
    }
}


impl Konachan {
    /// Create a new instance of this site
    pub fn new(fetcher: Fetcher) -> Self {
        Konachan {
            name: "Konachan",
            fetcher,
            max_ratelimit: 5,
            ratelimit_remaining: 5,
            ratelimit_reset: None,
        }
    }

    pub fn icon(&self) -> &'static [u8] { KONACHAN_ICON }

    /// Get the corresponding value of [`Site`], consuming self
    pub fn into_site(self) -> Site { Site::Konachan(self) }

    /// Checks if the site's API is available
//     pub async fn is_available(&self) -> FetchResult<bool> {
//         let fetcher = &self.fetcher;
//
//         let response = fetcher.fetch_url(TEST_URL).await?;
//
//         Ok(response.status().is_success())
//     }



    /// Get a number of random posts from a specific category (max 100)
    ///
    /// The tags contain order:random by default, you shouldn't add it
    ///
    /// Include the rating and other parameters in the tags. The tags must be separated by a whitespace, negative tags too
    pub async fn get_random_posts(&mut self, count: u16, tags: Option<String>) -> FetchResult<KonachanResponse> {
        if self.ratelimit_remaining == 0 { return Err(RateLimitError); }
        if count > 100 { return Err(FetchError::InvalidArgumentError("Count is more than allowed.")); }

        let fetcher = &self.fetcher;

        let url = if let Some(tags) = tags.map(|t| t.trim().to_string()) && tags != "" {
            let encoded_tags = tags.to_string().split(" ").collect::<Vec<&str>>().join("+");
            format!("{}+{}&limit={count}", RANDOM_URL, encoded_tags)
        } else {
            format!("{}&limit={count}", RANDOM_URL)
        };

        let res = fetcher.fetch_url(&url).await?;

        let current = Instant::now();
        if let Some(ratelimit_reset) = self.ratelimit_reset {
            if ratelimit_reset < current {
                self.ratelimit_reset = Some(current + Duration::from_secs(1));
                self.ratelimit_remaining = self.max_ratelimit;
            } else {
                self.ratelimit_remaining -= 1;
            }
        } else {
            self.ratelimit_reset = Some(current + Duration::from_secs(1));
            self.ratelimit_remaining = 20;
        }

        // Convert the site's response to the struct
        let parsed_response = res.json::<Vec<KonachanPost>>().await?;

        if parsed_response.is_empty() { return Err(FetchError::ResponseError("The api returned no posts".to_string())); }

        Ok(KonachanResponse{ results: parsed_response })
    }

    /// Fetch the image from an already requested post (this'll use the file_url field)
    pub async fn get_image_from_post(&self, post: &KonachanPost) -> FetchResult<Bytes> {
        let fetcher = &self.fetcher;

        let bytes = fetcher.fetch_image(&post.file_url).await?;

        Ok(bytes)
    }

    /// Get a random image
    ///
    /// The tags contain order:random by default, you shouldn't add it
    ///
    /// Include the rating and other parameters in the tags. The tags must be separated by a whitespace, negative tags too
    pub async fn get_random_image(&mut self, tags: Option<String>) -> FetchResult<Bytes> {
        let posts = self.get_random_posts(1, tags).await?;
        let post = &posts.results[0];

        let image = self.get_image_from_post(post).await?;

        Ok(image)
    }


    /// Fetches **all** of the tags from konachan and parses them.
    ///
    /// This doesn't filter unused or other tags. Use [`get_all_tags_filtered`] for that
    pub async fn get_all_tags_raw(&self) -> FetchResult<Vec<KonachanTag>> {
        let fetcher = &self.fetcher;

        let res = fetcher.fetch_url("https://konachan.com/tag.json?limit=0").await?;
        let parsed = res.json::<Vec<KonachanTagSerde>>().await?;
        let tags = parsed.into_iter().map(Into::into).collect();

        Ok(tags)
    }

    /// Gets all the tags from konachan and removes the ones with 0 post count and other useless tags (like '!')
    pub async fn get_all_tags_filtered(&self) -> FetchResult<Vec<KonachanTag>> {
        let tags = self.get_all_tags_raw().await?.into_iter();

        let filtered = tags.filter(|i| i.count > 0 && i.name.len() > 1 && !(i.name.starts_with("#") && i.category == KonachanTagCategory::General))
            .collect();

        Ok(filtered)
    }
}



//--- Response formats ---
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, Hash, EnumDisplay, Serialize, Deserialize)]
#[strum(serialize_all = "lowercase")]
pub enum KonachanRating {
    Safe,
    Questionable,
    Explicit,
}

impl From<KonachanRating> for Rating {
    fn from(value: KonachanRating) -> Self {
        match value {
            KonachanRating::Safe => Self::General,
            KonachanRating::Questionable => Self::Questionable,
            KonachanRating::Explicit => Self::Explicit,
        }
    }
}
impl From<Rating> for KonachanRating {
    fn from(value: Rating) -> Self {
        match value {
            Rating::General => Self::Safe,
            Rating::Sensitive => Self::Questionable,
            Rating::Questionable => Self::Questionable,
            Rating::Explicit => Self::Explicit,
        }
    }
}


fn parse_rating<'de, D>(deserializer: D) -> Result<KonachanRating, D::Error>
where D: Deserializer<'de>
{
    let val = String::deserialize(deserializer)?;
    match val.as_ref() {
        "s" | "safe" => Ok(KonachanRating::Safe),
        "q" | "questionable" => Ok(KonachanRating::Questionable),
        "e" | "explicit" => Ok(KonachanRating::Explicit),
        _ => Err(serde::de::Error::custom(format!("failed to parse rating: {val}"))),
    }
}

/// The structure of a post for Konachan
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KonachanPost {
    pub id: u64,
    /// Separated by spaces
    pub tags: String,
    /// Unix seconds
    pub created_at: Option<u64>,
    /// Unix seconds
    pub updated_at: Option<u64>,
    pub creator_id: Option<u64>,
    pub author: Option<String>,
    pub source: Option<String>,
    pub score: Option<u64>,
    pub md5: String,
    pub file_ext: String,
    pub file_url: String,
    pub preview_url: String,
    pub sample_url: String,
    pub jpeg_url: String,
    #[serde(deserialize_with="parse_rating")]
    pub rating: KonachanRating,
}

/// The structure that the API of the site will return
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KonachanResponse {
    pub results: Vec<KonachanPost>
}



// Implement into generic post
impl From<KonachanPost> for Post {
    fn from(post: KonachanPost) -> Post {
        Post {
            id: post.id.to_string(),
            image_url: post.file_url,
            rating: post.rating.into(),
            image_source: post.source,
            artist_name: post.author,
        }
    }
}

impl From<KonachanResponse> for Posts {
    fn from(response: KonachanResponse) -> Posts {
        response.results.into_iter().map(Into::into).collect()
    }
}



// -- Tags --
#[derive(Deserialize)]
struct KonachanTagSerde {
    pub name: String,
    /// Number of posts using the tag
    pub count: i64, // some posts have negative counts lol
    #[serde(rename="type", deserialize_with="parse_tag_type")]
    pub category: KonachanTagCategory,
    pub ambiguous: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KonachanTag {
    pub name: String,
    pub lowercase_name: String,
    /// Number of posts using the tag
    pub count: u64,
    pub category: KonachanTagCategory,
    pub ambiguous: bool,
}

impl From<KonachanTagSerde> for KonachanTag {
    fn from(value: KonachanTagSerde) -> Self {
        KonachanTag {
            name: value.name.clone(),
            lowercase_name: value.name.to_lowercase(),
            count: value.count.max(0) as u64,
            category: value.category,
            ambiguous: value.ambiguous,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumIter, Hash, EnumDisplay, Serialize, Deserialize)]
pub enum KonachanTagCategory {
    General,
    Artist,
    Copyright,
    Character,
    Style,
    Circle,
    Other,
}

fn parse_tag_type<'de, D>(deserializer: D) -> Result<KonachanTagCategory, D::Error>
where D: Deserializer<'de>
{
    let val = u64::deserialize(deserializer)?;
    match val {
        0 => Ok(KonachanTagCategory::General),
        1 => Ok(KonachanTagCategory::Artist),
        3 => Ok(KonachanTagCategory::Copyright),
        4 => Ok(KonachanTagCategory::Character),
        5 => Ok(KonachanTagCategory::Style),
        6 => Ok(KonachanTagCategory::Circle),
        _ => Ok(KonachanTagCategory::Other),
    }
}