use yt_core::VideoFilter;
use yt_db::Database;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Database::connect_in_memory().await?;
    let videos = db.videos().list(VideoFilter::All).await?;
    println!(
        "BeyondYouTube workspace initialized ({} videos loaded).",
        videos.len()
    );
    Ok(())
}
