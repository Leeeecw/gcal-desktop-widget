#[cfg(test)]
mod tests {
 use super::*;
 use crate::session::test_login;
 use chrono_tz::{Asia::Seoul,America::New_York};
 fn timed(date:&str,time:&str)->EventEndpoint{EventEndpoint{date:date.into(),time:Some(time.into())}}
 fn event(id:&str)->Value{json!({"id":id,"recurringEventId":"r","start":{"date":"2026-12-14"},"end":{"date":"2026-12-17"}})}
 #[test]
 fn exclusive_dates_and_precise_clocks(){
  let mut raw=event("1");
  let e=google_event_to_model(raw.clone()).unwrap();
  assert_eq!(e.end_date,"2026-12-16");assert!(e.is_recurring_instance);
  raw["end"]=raw["start"].clone();
  assert_eq!(google_event_to_model(raw).unwrap().end_date,"2026-12-14");
  let p=EventPatch{end:Some(EventEndpoint{date:"2026-12-12".into(),time:None}),..Default::default()};
  assert_eq!(model_patch_to_google_body(&p).unwrap()["end"]["date"],"2026-12-13");
  for s in ["00","00.001","30"]{
   let r=json!({"id":"2","start":{"dateTime":"2026-12-14T13:00:00Z"},"end":{"dateTime":format!("2026-12-14T15:00:{s}Z")}});
   let e=convert(r,&Seoul).unwrap();
   assert_eq!(e.end_time.unwrap(),format!("00:00:{s}"));
   assert_eq!(e.end_date,"2026-12-15");
  }
  assert_eq!(model_patch_to_google_body(&EventPatch{title:Some("변경".into()),..Default::default()}).unwrap(),json!({"summary":"변경"}))
 }
 #[test]
 fn dst_gap_fold_and_different_offsets(){
  let encode=|d,t|boundary(&timed(d,t),false,&New_York);
  assert!(encode("2026-03-08","02:30:00").unwrap_err().message.contains("없는 시간"));
  assert!(encode("2026-11-01","01:30:00").unwrap_err().message.contains("두 번"));
  assert_eq!(encode("2026-03-08","01:30:00").unwrap()["dateTime"],"2026-03-08T01:30:00-05:00");
  assert_eq!(encode("2026-03-08","03:30:00").unwrap()["dateTime"],"2026-03-08T03:30:00-04:00");
 }
 #[tokio::test]
 async fn complete_pages_and_errors(){
  use mockito::Matcher;
  let (_d,g)=test_login(i64::MAX);
  let mut s=mockito::Server::new_async().await;
  let c=GcalClient::new(&s.url(),&s.url());
  let path="/calendars/primary/events";
  for (pages,count) in [
   (vec![json!({"items":[event("A")],"nextPageToken":"x"}),json!({"items":[],"nextPageToken":"y"}),json!({"items":[event("B")]})],2),
   (vec![json!({})],0),
   (vec![json!({"items":vec![event("A");2500]})],2500),
   (vec![json!({"nextPageToken":"x"}),json!({"nextPageToken":"x"})],-1),
   (vec![json!({"nextPageToken":"x"}),json!(null)],-2)
  ]{
   let mut mocks=vec![];
   for (i,page) in pages.iter().enumerate(){
     let query=format!("singleEvents=true&orderBy=startTime&maxResults=2500&timeMin=min&timeMax=max{}",["","&pageToken=x","&pageToken=y"][i]);
     mocks.push(s.mock("GET",path).match_query(Matcher::Exact(query)).with_status(if page.is_null(){429}else{200}).with_body(page.to_string()).expect(1).create_async().await);
   }
   let result=c.list_events(&g,"min","max").await;
   if count<0{assert_eq!(result.unwrap_err().kind,if count == -2{AppErrorKind::RateLimited}else{AppErrorKind::ApiError})}
   else{let events=result.unwrap();assert_eq!(events.len(),count as usize);if count==2{assert_eq!(events[1].id,"B")}}
   for m in mocks{m.assert_async().await;}
  }
 }
}
