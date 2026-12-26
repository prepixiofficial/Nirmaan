use anyhow::{Context, Result};
use serde::Deserialize;
use std::{future::Future, pin::Pin, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedPage {
    pub url: String,
    pub content: String,
}

pub trait WebSearchProvider: Send + Sync {
    fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SearchResult>>> + Send + '_>>;

    fn extract(
        &self,
        url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractedPage>> + Send + '_>>;
}

pub struct TavilyProvider {
    client: reqwest::Client,
    api_key: String,
}

impl TavilyProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            client: bounded_client(),
            api_key,
        }
    }
}

impl WebSearchProvider for TavilyProvider {
    fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SearchResult>>> + Send + '_>> {
        let query = query.to_string();
        let limit = limit.clamp(1, 10);
        Box::pin(async move {
            let response = self
                .client
                .post("https://api.tavily.com/search")
                .json(&serde_json::json!({
                    "api_key": self.api_key,
                    "query": query,
                    "search_depth": "basic",
                    "max_results": limit
                }))
                .send()
                .await
                .context("Tavily request failed")?;
            let status = response.status();
            let body = response
                .text()
                .await
                .context("could not read Tavily response")?;
            if !status.is_success() {
                anyhow::bail!("Tavily returned HTTP {status}");
            }
            parse_tavily(&body, limit)
        })
    }

    fn extract(
        &self,
        _url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractedPage>> + Send + '_>> {
        Box::pin(async { anyhow::bail!("Tavily extraction is not enabled by this adapter") })
    }
}

pub struct FirecrawlProvider {
    client: reqwest::Client,
    api_key: String,
}

impl FirecrawlProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            client: bounded_client(),
            api_key,
        }
    }
}

impl WebSearchProvider for FirecrawlProvider {
    fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SearchResult>>> + Send + '_>> {
        let query = query.to_string();
        let limit = limit.clamp(1, 10);
        Box::pin(async move {
            let response = self
                .client
                .post("https://api.firecrawl.dev/v1/search")
                .bearer_auth(&self.api_key)
                .json(&serde_json::json!({
                    "query": query,
                    "limit": limit
                }))
                .send()
                .await
                .context("Firecrawl request failed")?;
            let status = response.status();
            let body = response
                .text()
                .await
                .context("could not read Firecrawl response")?;
            if !status.is_success() {
                anyhow::bail!("Firecrawl returned HTTP {status}");
            }
            parse_firecrawl(&body, limit)
        })
    }

    fn extract(
        &self,
        url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractedPage>> + Send + '_>> {
        let url = url.to_string();
        Box::pin(async move {
            let response = self
                .client
                .post("https://api.firecrawl.dev/v1/scrape")
                .bearer_auth(&self.api_key)
                .json(&serde_json::json!({
                    "url": url,
                    "formats": ["markdown"]
                }))
                .send()
                .await
                .context("Firecrawl extraction request failed")?;
            let status = response.status();
            let body = response
                .text()
                .await
                .context("could not read Firecrawl extraction response")?;
            if !status.is_success() {
                anyhow::bail!("Firecrawl returned HTTP {status}");
            }
            parse_firecrawl_extract(&body, &url)
        })
    }
}

pub struct BraveProvider {
    client: reqwest::Client,
    api_key: String,
}

impl BraveProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            client: bounded_client(),
            api_key,
        }
    }
}

impl WebSearchProvider for BraveProvider {
    fn search(
        &self,
        query: &str,
        limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<SearchResult>>> + Send + '_>> {
        let query = query.to_string();
        let limit = limit.clamp(1, 10);
        Box::pin(async move {
            let response = self
                .client
                .get("https://api.search.brave.com/res/v1/web/search")
                .header("X-Subscription-Token", &self.api_key)
                .query(&[("q", query), ("count", limit.to_string())])
                .send()
                .await
                .context("Brave Search request failed")?;
            let status = response.status();
            let body = response
                .text()
                .await
                .context("could not read Brave Search response")?;
            if !status.is_success() {
                anyhow::bail!("Brave Search returned HTTP {status}");
            }
            parse_brave(&body, limit)
        })
    }

    fn extract(
        &self,
        _url: &str,
    ) -> Pin<Box<dyn Future<Output = Result<ExtractedPage>> + Send + '_>> {
        Box::pin(async { anyhow::bail!("Brave Search extraction is not enabled by this adapter") })
    }
}

fn bounded_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub fn provider_for(name: &str) -> Result<Box<dyn WebSearchProvider>> {
    match name.to_ascii_lowercase().as_str() {
        "tavily" => std::env::var("TAVILY_API_KEY")
            .map(|key| Box::new(TavilyProvider::new(key)) as Box<dyn WebSearchProvider>)
            .context("TAVILY_API_KEY is not set"),
        "firecrawl" => std::env::var("FIRECRAWL_API_KEY")
            .map(|key| Box::new(FirecrawlProvider::new(key)) as Box<dyn WebSearchProvider>)
            .context("FIRECRAWL_API_KEY is not set"),
        "brave" => std::env::var("BRAVE_SEARCH_API_KEY")
            .map(|key| Box::new(BraveProvider::new(key)) as Box<dyn WebSearchProvider>)
            .context("BRAVE_SEARCH_API_KEY is not set"),
        _ => anyhow::bail!("unsupported search provider: {name}"),
    }
}

pub async fn search(
    provider: &dyn WebSearchProvider,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchResult>> {
    provider.search(query, limit).await
}

#[derive(Debug, Deserialize)]
struct TavilyResponse {
    #[serde(default)]
    results: Vec<TavilyResult>,
}

#[derive(Debug, Deserialize)]
struct TavilyResult {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    content: String,
}

fn parse_tavily(body: &str, limit: usize) -> Result<Vec<SearchResult>> {
    let response: TavilyResponse =
        serde_json::from_str(body).context("Tavily returned malformed JSON")?;
    Ok(response
        .results
        .into_iter()
        .take(limit)
        .map(|item| SearchResult {
            title: item.title,
            url: item.url,
            snippet: item.content,
        })
        .collect())
}

#[derive(Debug, Deserialize)]
struct FirecrawlResponse {
    #[serde(default)]
    data: Vec<FirecrawlResult>,
}

#[derive(Debug, Deserialize)]
struct FirecrawlResult {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    description: String,
}

fn parse_firecrawl(body: &str, limit: usize) -> Result<Vec<SearchResult>> {
    let response: FirecrawlResponse =
        serde_json::from_str(body).context("Firecrawl returned malformed JSON")?;
    Ok(response
        .data
        .into_iter()
        .take(limit)
        .map(|item| SearchResult {
            title: item.title,
            url: item.url,
            snippet: item.description,
        })
        .collect())
}

#[derive(Debug, Deserialize)]
struct FirecrawlExtractResponse {
    data: Option<FirecrawlExtractData>,
}

#[derive(Debug, Deserialize)]
struct FirecrawlExtractData {
    #[serde(default)]
    markdown: String,
}

fn parse_firecrawl_extract(body: &str, url: &str) -> Result<ExtractedPage> {
    let response: FirecrawlExtractResponse =
        serde_json::from_str(body).context("Firecrawl returned malformed JSON")?;
    let content = response.data.map(|data| data.markdown).unwrap_or_default();
    Ok(ExtractedPage {
        url: url.to_string(),
        content,
    })
}

#[derive(Debug, Deserialize)]
struct BraveResponse {
    #[serde(default)]
    web: Option<BraveWeb>,
}

#[derive(Debug, Deserialize)]
struct BraveWeb {
    #[serde(default)]
    results: Vec<BraveResult>,
}

#[derive(Debug, Deserialize)]
struct BraveResult {
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    description: String,
}

fn parse_brave(body: &str, limit: usize) -> Result<Vec<SearchResult>> {
    let response: BraveResponse =
        serde_json::from_str(body).context("Brave Search returned malformed JSON")?;
    Ok(response
        .web
        .map(|web| web.results)
        .unwrap_or_default()
        .into_iter()
        .take(limit)
        .map(|item| SearchResult {
            title: item.title,
            url: item.url,
            snippet: item.description,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tavily_results() {
        let body =
            r#"{"results":[{"title":"Example","url":"https://example.com","content":"snippet"}]}"#;
        let results = parse_tavily(body, 5).unwrap();
        assert_eq!(results[0].title, "Example");
        assert_eq!(results[0].snippet, "snippet");
    }

    #[test]
    fn parses_firecrawl_results() {
        let body =
            r#"{"data":[{"title":"Example","url":"https://example.com","description":"snippet"}]}"#;
        let results = parse_firecrawl(body, 5).unwrap();
        assert_eq!(results[0].url, "https://example.com");
    }

    #[test]
    fn parses_brave_results() {
        let body = r#"{"web":{"results":[{"title":"Example","url":"https://example.com","description":"snippet"}]}}"#;
        let results = parse_brave(body, 5).unwrap();
        assert_eq!(results[0].snippet, "snippet");
    }

    #[test]
    fn parses_firecrawl_extraction() {
        let page = parse_firecrawl_extract(
            r#"{"data":{"markdown":"Page content"}}"#,
            "https://example.com",
        )
        .unwrap();
        assert_eq!(page.content, "Page content");
    }

    #[test]
    fn rejects_malformed_search_json() {
        assert!(parse_tavily("{bad", 5).is_err());
        assert!(parse_firecrawl("{bad", 5).is_err());
        assert!(parse_brave("{bad", 5).is_err());
    }
}
