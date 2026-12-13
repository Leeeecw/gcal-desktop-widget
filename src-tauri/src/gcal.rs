use crate::{models::*, oauth, session::ActiveGrant};
use chrono::{DateTime, Local, NaiveDate, NaiveTime};
use reqwest::{Client, Method, Url};
use serde_json::{json, Value};
use std::collections::HashSet;

pub type GoogleEventRaw = Value;
pub fn google_event_to_model(raw: GoogleEventRaw) -> Option<CalendarEvent> {
    convert(raw, &Local)
}
fn convert<T: TimeZone>(r: Value, z: &T) -> Option<CalendarEvent> {
    if r["status"] == "cancelled" {
        return None;
    }
    let text = |k: &str| r[k].as_str().map(String::from);
    let all_day = r["start"]["date"].is_string();
    let (start_date, end_date, start_time, end_time) = if all_day {
        let start = r["start"]["date"].as_str()?.parse::<NaiveDate>().ok()?;
        let end = r["end"]["date"].as_str()?.parse::<NaiveDate>().ok()?;
        (
            start.to_string(),
            end.pred_opt()?.max(start).to_string(),
            None,
            None,
        )
    } else {
        let local = |k: &str| {
            DateTime::parse_from_rfc3339(r[k]["dateTime"].as_str()?)
                .ok()
                .map(|t| t.with_timezone(z))
        };
        let (a, b) = (local("start")?, local("end")?);
        (
            a.date_naive().to_string(),
            b.date_naive().to_string(),
            Some(a.time().format("%H:%M:%S%.f").to_string()),
            Some(b.time().format("%H:%M:%S%.f").to_string()),
        )
    };
    Some(CalendarEvent {
        id: text("id")?,
        title: text("summary").unwrap_or_default(),
        memo: text("description").unwrap_or_default(),
        all_day,
        start_date,
        end_date,
        start_time,
        end_time,
        color_id: text("colorId"),
        is_recurring_instance: r["recurringEventId"].is_string(),
        html_link: text("htmlLink"),
    })
}
use chrono::{LocalResult, NaiveDateTime, SecondsFormat, TimeZone};

fn encode_local<Tz: TimeZone>(zone: &Tz, wall: NaiveDateTime) -> Result<String, &'static str> {
    match zone.from_local_datetime(&wall) {
        LocalResult::Single(dt) => Ok(dt.to_rfc3339_opts(SecondsFormat::AutoSi, false)),
        LocalResult::None => {
            Err("해당 지역에서 사용할 수 없는 시간입니다. 다른 시간을 선택해 주세요.")
        }
        LocalResult::Ambiguous(_, _) => {
            Err("두 번 나타나는 시간입니다. 다른 시간을 선택해 주세요.")
        }
    }
}
fn boundary<T: TimeZone>(e: &EventEndpoint, end: bool, patch: bool, zone: &T) -> ApiResult<Value> {
    let error = || ApiErrorPayload::api("날짜와 시간을 확인해 주세요.");
    let date = e.date.parse::<NaiveDate>().map_err(|_| error())?;
    if let Some(s) = &e.time {
        let t = NaiveTime::parse_from_str(s, "%H:%M:%S%.f").map_err(|_| error())?;
        let dt = encode_local(zone, date.and_time(t)).map_err(ApiErrorPayload::api)?;
        // PATCH merges start/end objects; explicitly clear date when switching from all-day.
        Ok(if patch {
            json!({"dateTime": dt, "date": null})
        } else {
            json!({"dateTime": dt})
        })
    } else {
        let day = if end { date.succ_opt().ok_or_else(error)? } else { date }.to_string();
        Ok(if patch {
            json!({"date": day, "dateTime": null, "timeZone": null})
        } else {
            json!({"date": day})
        })
    }
}
pub fn model_input_to_google_body(e: &EventInput) -> ApiResult<Value> {
    if !e.all_day && (e.start_time.is_none() || e.end_time.is_none()) {
        return Err(ApiErrorPayload::api("시작과 종료 시간을 입력해 주세요."));
    }
    build_body(
        &EventPatch {
            title: Some(e.title.clone()),
            memo: Some(e.memo.clone()),
            color_id: e.color_id.clone().map(Some),
            start: Some(EventEndpoint {
                date: e.start_date.clone(),
                time: if e.all_day {
                    None
                } else {
                    e.start_time.clone()
                },
            }),
            end: Some(EventEndpoint {
                date: e.end_date.clone(),
                time: if e.all_day { None } else { e.end_time.clone() },
            }),
        },
        false,
    )
}
pub fn model_patch_to_google_body(e: &EventPatch) -> ApiResult<Value> {
    build_body(e, true)
}
fn build_body(e: &EventPatch, patch: bool) -> ApiResult<Value> {
    let mut b = json!({});
    if let Some(t) = &e.title {
        if t.trim().is_empty() {
            return Err(ApiErrorPayload::api("제목을 입력해 주세요."));
        }
        b["summary"] = json!(t)
    }
    if let Some(m) = &e.memo {
        b["description"] = json!(m)
    }
    if let Some(color) = &e.color_id {
        if !matches!(
            color.as_deref(),
            None | Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10" | "11")
        ) {
            return Err(ApiErrorPayload::api("일정 색상을 확인해 주세요."));
        }
        b["colorId"] = json!(color);
    }
    if let Some(s) = &e.start {
        b["start"] = boundary(s, false, patch, &Local)?
    }
    if let Some(s) = &e.end {
        b["end"] = boundary(s, true, patch, &Local)?
    }
    Ok(b)
}
fn malformed() -> ApiErrorPayload {
    ApiErrorPayload::api("Google 일정 응답을 읽지 못했습니다.")
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventsPage {
    #[serde(default)]
    items: Vec<GoogleEventRaw>,
    next_page_token: Option<String>,
}
pub struct GcalClient {
    http: Client,
    api_base: String,
    token_endpoint: String,
}
impl GcalClient {
    pub fn new(api_base: &str, token_endpoint: &str) -> Self {
        Self {
            http: oauth::client(),
            api_base: api_base.into(),
            token_endpoint: token_endpoint.into(),
        }
    }
    fn url(&self, id: Option<&str>) -> ApiResult<Url> {
        let mut url = Url::parse(&format!("{}/calendars/primary/events", self.api_base))
            .map_err(|_| malformed())?;
        if let Some(v) = id {
            if matches!(v, "" | "." | "..") {
                return Err(malformed());
            }
            url.path_segments_mut().map_err(|_| malformed())?.push(v);
        }
        Ok(url)
    }
    async fn request(
        &self,
        g: &ActiveGrant,
        method: Method,
        url: Url,
        body: Option<Value>,
    ) -> ApiResult<Value> {
        let mut token =
            oauth::ensure_valid_access_token(&self.http, g, &self.token_endpoint).await?;
        for attempt in 0..=1 {
            g.current()?;
            let mut req = self
                .http
                .request(method.clone(), url.clone())
                .bearer_auth(&token);
            if let Some(b) = &body {
                req = req.json(b)
            }
            let res = req.send().await.map_err(|_| ApiErrorPayload::offline())?;
            g.current()?;
            let status = res.status();
            if status.as_u16() == 401 {
                if attempt == 1 {
                    g.expire_if_current(&token)?;
                    return Err(ApiErrorPayload::expired());
                }
                token = oauth::access(&self.http, g, &self.token_endpoint, Some(&token)).await?;
                continue;
            }
            if !status.is_success() {
                return Err(oauth::response_error(
                    status.as_u16(),
                    &res.json().await.unwrap_or(Value::Null),
                ));
            }
            if method == Method::DELETE {
                return Ok(Value::Null);
            }
            return res.json().await.map_err(|_| malformed());
        }
        Err(malformed())
    }
    pub async fn list_events(
        &self,
        g: &ActiveGrant,
        time_min: &str,
        time_max: &str,
    ) -> ApiResult<Vec<CalendarEvent>> {
        let mut out = vec![];
        let mut seen = HashSet::new();
        let mut page = None::<String>;
        loop {
            let mut url = self.url(None)?;
            url.query_pairs_mut().extend_pairs([
                ("singleEvents", "true"),
                ("orderBy", "startTime"),
                ("maxResults", "2500"),
                ("timeMin", time_min),
                ("timeMax", time_max),
            ]);
            if let Some(token) = &page {
                url.query_pairs_mut().append_pair("pageToken", token);
            }
            let value = self.request(g, Method::GET, url, None).await?;
            let data: EventsPage = serde_json::from_value(value).map_err(|_| malformed())?;
            for item in data.items {
                if item["status"] != "cancelled" {
                    out.push(google_event_to_model(item).ok_or_else(malformed)?)
                }
            }
            match data.next_page_token.filter(|s| !s.is_empty()) {
                Some(v) if seen.insert(v.clone()) => page = Some(v),
                Some(_) => return Err(malformed()),
                None => return Ok(out),
            }
        }
    }
    pub async fn create_event(&self, g: &ActiveGrant, e: &EventInput) -> ApiResult<CalendarEvent> {
        google_event_to_model(
            self.request(
                g,
                Method::POST,
                self.url(None)?,
                Some(model_input_to_google_body(e)?),
            )
            .await?,
        )
        .ok_or_else(malformed)
    }
    pub async fn update_event(
        &self,
        g: &ActiveGrant,
        id: &str,
        e: &EventPatch,
    ) -> ApiResult<CalendarEvent> {
        google_event_to_model(
            self.request(
                g,
                Method::PATCH,
                self.url(Some(id))?,
                Some(model_patch_to_google_body(e)?),
            )
            .await?,
        )
        .ok_or_else(malformed)
    }
    pub async fn delete_event(&self, g: &ActiveGrant, id: &str) -> ApiResult<()> {
        self.request(g, Method::DELETE, self.url(Some(id))?, None)
            .await
            .map(|_| ())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_login;
    use chrono_tz::{America::New_York, Asia::Seoul};
    fn timed(date: &str, time: &str) -> EventEndpoint {
        EventEndpoint {
            date: date.into(),
            time: Some(time.into()),
        }
    }
    fn event(id: &str) -> Value {
        json!({"id":id,"recurringEventId":"r","start":{"date":"2026-12-14"},"end":{"date":"2026-12-17"}})
    }
    #[test]
    fn exclusive_dates_and_precise_clocks() {
        let mut raw = event("1");
        let e = google_event_to_model(raw.clone()).unwrap();
        assert_eq!(e.end_date, "2026-12-16");
        assert!(e.is_recurring_instance);
        raw["end"] = raw["start"].clone();
        assert_eq!(google_event_to_model(raw).unwrap().end_date, "2026-12-14");
        let p = EventPatch {
            end: Some(EventEndpoint {
                date: "2026-12-12".into(),
                time: None,
            }),
            ..Default::default()
        };
        assert_eq!(
            model_patch_to_google_body(&p).unwrap()["end"]["date"],
            "2026-12-13"
        );
        for s in ["00", "00.001", "30"] {
            let r = json!({"id":"2","start":{"dateTime":"2026-12-14T13:00:00Z"},"end":{"dateTime":format!("2026-12-14T15:00:{s}Z")}});
            let e = convert(r, &Seoul).unwrap();
            assert_eq!(e.end_time.unwrap(), format!("00:00:{s}"));
            assert_eq!(e.end_date, "2026-12-15");
        }
        assert_eq!(
            model_patch_to_google_body(&EventPatch {
                title: Some("변경".into()),
                ..Default::default()
            })
            .unwrap(),
            json!({"summary":"변경"})
        )
    }
    #[test]
    fn dst_gap_fold_and_different_offsets() {
        let encode = |d, t| boundary(&timed(d, t), false, false, &New_York);
        assert!(encode("2026-03-08", "02:30:00")
            .unwrap_err()
            .message
            .contains("없는 시간"));
        assert!(encode("2026-11-01", "01:30:00")
            .unwrap_err()
            .message
            .contains("두 번"));
        assert_eq!(
            encode("2026-03-08", "01:30:00").unwrap()["dateTime"],
            "2026-03-08T01:30:00-05:00"
        );
        assert_eq!(
            encode("2026-03-08", "03:30:00").unwrap()["dateTime"],
            "2026-03-08T03:30:00-04:00"
        );
    }
    #[tokio::test]
    async fn event_colors_round_trip_and_reset_without_overwriting_other_fields() {
        use mockito::Matcher;
        let (_d, grant) = test_login(i64::MAX);
        let mut server = mockito::Server::new_async().await;
        let client = GcalClient::new(&server.url(), &server.url());
        let mut response = event("e1");
        response["colorId"] = json!("11");
        let input: EventInput = serde_json::from_value(json!({
            "title":"여행", "memo":"", "allDay":true, "colorId":"11",
            "startDate":"2026-12-14", "endDate":"2026-12-16"
        })).unwrap();
        let create = server.mock("POST", "/calendars/primary/events")
            .match_body(Matcher::Json(json!({
                "summary":"여행","description":"","colorId":"11",
                "start":{"date":"2026-12-14"}, "end":{"date":"2026-12-17"}
            })))
            .with_body(response.to_string())
            .create_async().await;
        let saved = client.create_event(&grant, &input).await.unwrap();
        assert_eq!(saved.color_id.as_deref(), Some("11"));
        create.assert_async().await;

        for color in [json!("5"), Value::Null] {
            let payload = json!({"colorId":color});
            let patch: EventPatch = serde_json::from_value(payload.clone()).unwrap();
            response["colorId"] = color.clone();
            let update = server.mock("PATCH", "/calendars/primary/events/e1")
                .match_body(Matcher::Json(payload))
                .with_body(response.to_string())
                .create_async().await;
            let edited = client.update_event(&grant, "e1", &patch).await.unwrap();
            assert_eq!(edited.color_id.as_deref(), color.as_str());
            update.assert_async().await;
        }
    }
    #[test]
    fn patch_clears_conflicting_start_end_fields_on_type_switch() {
        let to_timed = model_patch_to_google_body(&EventPatch {
            start: Some(timed("2026-12-14", "09:00:00")),
            end: Some(timed("2026-12-14", "10:00:00")),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(to_timed["start"]["date"], Value::Null);
        assert!(to_timed["start"]["dateTime"].is_string());
        assert_eq!(to_timed["end"]["date"], Value::Null);
        assert!(to_timed["end"]["dateTime"].is_string());

        let to_all_day = model_patch_to_google_body(&EventPatch {
            start: Some(EventEndpoint {
                date: "2026-12-14".into(),
                time: None,
            }),
            end: Some(EventEndpoint {
                date: "2026-12-15".into(),
                time: None,
            }),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            to_all_day,
            json!({
                "start": {"date": "2026-12-14", "dateTime": null, "timeZone": null},
                "end": {"date": "2026-12-16", "dateTime": null, "timeZone": null}
            })
        );

        let create_timed = model_input_to_google_body(&EventInput {
            title: "회의".into(),
            memo: "".into(),
            all_day: false,
            start_date: "2026-12-14".into(),
            end_date: "2026-12-14".into(),
            start_time: Some("09:00:00".into()),
            end_time: Some("10:00:00".into()),
            color_id: None,
        })
        .unwrap();
        assert!(create_timed["start"].get("date").is_none());
        assert!(create_timed["end"].get("date").is_none());
    }
    #[test]
    fn unedited_colors_are_omitted_and_invalid_writes_rejected() {
        let input: EventInput = serde_json::from_value(json!({
            "title":"a", "memo":"", "allDay":true, "startDate":"2026-12-14", "endDate":"2026-12-14"
        })).unwrap();
        assert!(model_input_to_google_body(&input).unwrap().get("colorId").is_none());
        let patch: EventPatch = serde_json::from_value(json!({"memo":"x"})).unwrap();
        assert_eq!(model_patch_to_google_body(&patch).unwrap(), json!({"description":"x"}));
        for bad in ["", "0", "01", "12", "#ffffff"] {
            let patch: EventPatch = serde_json::from_value(json!({"colorId":bad})).unwrap();
            assert!(model_patch_to_google_body(&patch).is_err());
        }
    }
    #[tokio::test]
    async fn complete_pages_and_errors() {
        use mockito::Matcher;
        let (_d, g) = test_login(i64::MAX);
        let mut s = mockito::Server::new_async().await;
        let c = GcalClient::new(&s.url(), &s.url());
        let path = "/calendars/primary/events";
        for (pages, count) in [
            (
                vec![
                    json!({"items":[event("A")],"nextPageToken":"x"}),
                    json!({"items":[],"nextPageToken":"y"}),
                    json!({"items":[event("B")]}),
                ],
                2,
            ),
            (vec![json!({})], 0),
            (vec![json!({"items":vec![event("A");2500]})], 2500),
            (
                vec![json!({"nextPageToken":"x"}), json!({"nextPageToken":"x"})],
                -1,
            ),
            (vec![json!({"nextPageToken":"x"}), json!(null)], -2),
        ] {
            let mut mocks = vec![];
            for (i, page) in pages.iter().enumerate() {
                let query = format!(
                    "singleEvents=true&orderBy=startTime&maxResults=2500&timeMin=min&timeMax=max{}",
                    ["", "&pageToken=x", "&pageToken=y"][i]
                );
                mocks.push(
                    s.mock("GET", path)
                        .match_query(Matcher::Exact(query))
                        .with_status(if page.is_null() { 429 } else { 200 })
                        .with_body(page.to_string())
                        .expect(1)
                        .create_async()
                        .await,
                );
            }
            let result = c.list_events(&g, "min", "max").await;
            if count < 0 {
                assert_eq!(
                    result.unwrap_err().kind,
                    if count == -2 {
                        AppErrorKind::RateLimited
                    } else {
                        AppErrorKind::ApiError
                    }
                )
            } else {
                let events = result.unwrap();
                assert_eq!(events.len(), count as usize);
                if count == 2 {
                    assert_eq!(events[1].id, "B")
                }
            }
            for m in mocks {
                m.assert_async().await;
            }
        }
    }
}
