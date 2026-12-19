mod italian;
mod trash;
mod weather;

use axum::{
    Router,
    body::Body,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use jiff::{Unit, ZonedDateTime};
use reqwest::ClientBuilder;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use std::{env::var, sync::Arc, time::Duration};

/// Default port for the server
const DEFAULT_PORT: u16 = 9999;

/// Default timeout set for fetching data is 5 seconds
const DEFAULT_TIMEOUT: u64 = 5;

/// Config for sensitive information
/// trash_location should be a String that conforms to the the end of a
///  https://pgh.st url that contains an address already in URL approved formatting
/// (e.g. space is %20)
///
/// weather_api is a free API Key to api.weatherapi.com
///
/// weather_location is the location you'd like to look up, see weatherapi for available
/// values (city strings, zip codes, etc)
///
/// server_port is the port the data_fetcher runs on, the default is 9999
/// If this is not found in the config file, it will also check the environment variables
/// However the config file is the source of truth
///
/// fetch_timeout is the timeout for outbound request (in seconds), the default timeout is 5 seconds
/// If this is not found in the config file, it will also check the environment variables
/// However the config file is the source of truth
///
/// these are also checked in the environment if the config file does not through:
/// `DATA_FETCHER_TRASH_LOCATION`
/// `DATA_FETCHER_WEATHER_API_KEY`
/// `DATA_FETCHER_WEATHER_LOCATION`
/// `DATA_FETCHER_SEVER_PORT`
/// `DATA_FETCHER_TIMEOUT`
#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct Config {
    trash_location: String,
    weather_api: String,
    weather_location: String,
    #[serde(default = "default_port")]
    server_port: u16,
    #[serde(default = "default_timeout")]
    fetch_timeout: u64,
}

/// `Default` here means to check for the envvars first
/// Note: this is only used when there is not config file
impl ::std::default::Default for Config {
    fn default() -> Self {
        Self {
            trash_location: var("DATA_FETCHER_TRASH_LOCATION").unwrap_or_default(),
            weather_api: var("DATA_FETCHER_WEATHER_API_KEY").unwrap_or_default(),
            weather_location: var("DATA_FETCHER_WEATHER_LOCATION").unwrap_or_default(),
            server_port: default_port(),
            fetch_timeout: default_timeout(),
        }
    }
}

/// Sets the default port if it is not in the config file or if there is no config file
///
/// Checks environment variables first, otherwise uses the default port of 9999
fn default_port() -> u16 {
    var("DATA_FETCHER_SERVER_PORT")
        .unwrap_or(format!("{DEFAULT_PORT}"))
        .parse::<u16>()
        .unwrap_or(DEFAULT_PORT)
}

/// Sets the default timeout on outbound connections if it is not in the config file
/// or if there is no config file
///
/// Checks environment variables first otherwise uses the default timeout of 5 seconds
fn default_timeout() -> u64 {
    var("DATA_FETCHER_TIMEOUT")
        .unwrap_or(format!("{DEFAULT_TIMEOUT}"))
        .parse::<u64>()
        .unwrap_or(DEFAULT_TIMEOUT)
}

impl std::fmt::Display for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Trash location: {}\nWeather location: {}\nSever port: {}\nURL Fetch timeout: {}\n",
            self.trash_location, self.weather_location, self.server_port, self.fetch_timeout
        )
    }
}

#[derive(Debug, Error)]
enum Error {
    #[error("Error starting server:")]
    StartupError(#[from] std::io::Error),
    #[error("Error creating server client:")]
    ClientError(#[from] reqwest::Error),
    #[error("Error with Trash:")]
    TrashError(#[from] trash::TrashError),
    #[error("Error with Italian:")]
    ItalianError(#[from] italian::ItalianError),
    #[error("Error with Weather:")]
    WeatherError(#[from] weather::WeatherError),
    #[error("Error loading config:")]
    ConfigError(#[from] confy::ConfyError),
}

#[derive(Debug, Default, Serialize)]

struct GeneralInfo {
    updated_at: String,
}

#[derive(Debug, Default, Serialize)]
struct DisplayBoard {
    general: GeneralInfo,
    trash: trash::ShortTrashInfo,
    italian: italian::ItalianWord,
    weather: weather::ShortWeather,
}

async fn get_info(config: &Config) -> Result<DisplayBoard, Error> {
    let req_client = ClientBuilder::new()
        .timeout(Duration::from_secs(config.fetch_timeout))
        .build()?;

    let trash = trash::get_trash(&req_client, config).await?;
    println!("Trash: {trash:?}\n");

    let italian = italian::italian_word(&req_client).await?;
    println!("Italian: {italian:?}\n");

    let weather = weather::get_weather(&req_client, config).await?;
    println!("Weather: {weather:#?}\n");

    let now = ZonedDateTime::now().round(Unit::Second).unwrap();
    let general: GeneralInfo = GeneralInfo {
        updated_at: now.strftime("%Y-%m-%d %H:%M:%S").to_string(),
    };

    Ok(DisplayBoard {
        general,
        trash,
        italian,
        weather,
    })
}

async fn display_board(State(config): State<Arc<Config>>) -> impl IntoResponse {
    match get_info(&config).await {
        Ok(d) => Response::builder()
            .status(StatusCode::OK)
            .body(Body::from(serde_json::to_string(&d).unwrap()))
            .unwrap(),
        Err(_e) => Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Body::from(""))
            .unwrap(),
    }
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let config: Config = confy::load("data_fetcher", Some("default"))?;

    println!("Starting data_fetcher with config:\n{config}");

    let port = config.server_port;
    let app = Router::new()
        .route("/", get(display_board))
        .with_state(Arc::new(config));

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
