# Data Fetcher

A simple `data_fetcher` tool to help with home automation

## Build

### Locally

`make build`, `make build-docker`

### Primetime

`cargo build --release`

## Run

`docker compose up`, or `make run`

### Config

`~/.config/data_fetcher/default.toml`

```toml
trash_location = ""
weather_api = ""
weather_location = ""
```

NOTE: There are two option params for the config (`server_port` and `fetch_timeout`) These have the default values of: 

- `server_port`: 9999
- `fetch_timeout`: 5 (seconds)

You can include them in the config file or use the environment variables (`DATA_FETCHER_SEVER_PORT` and `DATA_FETCHER_TIMEOUT`) to set them. 
