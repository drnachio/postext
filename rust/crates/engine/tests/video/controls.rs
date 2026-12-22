use super::*;
use postext_engine::{
    Command, Owner,
    media::qr::Correction,
    vdt::{PlayShape, Video},
};

fn movie(v: &Snapshot) -> &Video {
    art(v).1.video.as_deref().unwrap()
}

#[test]
fn the_watch_address_and_player_resolve_times_and_overrides_independently() -> Result<()> {
    let resource = json!({"kind":"video","video":{"source":"youtube","url":"youtube.com/shorts/AbC_123-Xyz#t=1m3s",
        "start":0,"end":88.2,"player":{"controls":false,"autoplay":true,"loop":true,"privacy":false}}});
    let view = sample(resource, json!({"position":"here"}), SOURCE, |cfg| {
        cfg["videoStyle"] = json!({"player":{"controls":true,"fullscreen":false},"linkPoster":false,
          "playMark":{"shape":"triangle","backgroundOpacity":1.5},"qr":{"quietZone":10}});
    })?;
    let video = movie(&view);
    assert_eq!(video.link.as_deref(), Some("https://youtu.be/AbC_123-Xyz"));
    assert_eq!(video.poster_link(), None);
    assert_eq!(video.start, None);
    assert_eq!(video.end, Some(88.2));
    assert_eq!(
        video.embed_url.as_deref(),
        Some(
            "https://www.youtube.com/embed/AbC_123-Xyz?controls=0&autoplay=1&mute=1&loop=1&playlist=AbC_123-Xyz&fs=0&rel=0&playsinline=1&start=63&end=88"
        )
    );
    let mark = video.play_mark.as_ref().unwrap();
    assert_eq!(mark.shape, PlayShape::Triangle);
    assert_eq!(mark.background_opacity, 1.);
    let qr = video.qr.as_ref().unwrap();
    assert_eq!(qr.quiet_zone, 8);
    assert_eq!(qr.text.as_ref(), video.link.as_deref().unwrap());
    assert_eq!(qr.runs().count(), qr.symbol.runs().count());
    assert!(qr.runs().all(|r| r.x >= 0. && r.y >= 0. && r.right() <= qr.rect.width && r.bottom() <= qr.rect.height));
    Ok(())
}

#[test]
fn services_file_types_and_bad_addresses_do_not_start_a_player() -> Result<()> {
    let service = |source: &str, url: &str| {
        compose(json!({"kind":"video","video":{"source":source,"url":url}}), json!({"position":"here"}))
    };
    let unlisted = service("vimeo", "player.vimeo.com/video/81726?h=a1b2c3#t=1h2m3s")?;
    assert_eq!(movie(&unlisted).poster_link(), Some("https://vimeo.com/81726/a1b2c3#t=3723s"));
    assert_eq!(
        movie(&unlisted).embed_url.as_deref(),
        Some("https://player.vimeo.com/video/81726?h=a1b2c3&dnt=1&playsinline=1#t=3723s")
    );
    let short = service("youtube", "youtu.be/AbC_123-Xyz#t=2m")?;
    assert_eq!(movie(&short).poster_link(), Some("https://youtu.be/AbC_123-Xyz"));
    let bad = service("youtube", "https://vimeo.com/12")?;
    assert!(movie(&bad).embed_url.is_none());
    assert_eq!(movie(&bad).poster_link(), Some("https://vimeo.com/12"));
    let invalid = service("file", "data:text/plain,movie")?;
    assert!(movie(&invalid).link.is_none() && movie(&invalid).qr.is_none());
    let stream = service("file", " https://media.test/SEA.m3u8?x=1 ")?;
    assert_eq!(movie(&stream).mime_type, Some("application/vnd.apple.mpegurl"));
    let long = service("file", &format!("https://example.test/{}", "a".repeat(3000)))?;
    assert!(movie(&long).qr.is_none() && movie(&long).poster_link().is_some());
    Ok(())
}

#[test]
fn posterless_movies_are_drawn_without_any_image_command() -> Result<()> {
    let view = compose(json!({"file":"Reel.MP4","video":{"start":12,"end":26}}), json!({"position":"here"}))?;
    let video = movie(&view);
    assert_eq!(video.file_id.as_deref(), Some("Reel.MP4"));
    assert_eq!(video.media_fragment(), "#t=12,26");
    assert_eq!(video.mime_type, Some("video/mp4"));
    assert!(video.qr.is_none());
    let list = view.display_list(0)?;
    assert!(list.commands.iter().any(|c| matches!(c,Command::Push(g)if matches!(g.owner,Owner::Video(_)))));
    assert!(!list.commands.iter().any(|c| matches!(c, Command::Image(_))));
    assert_eq!(list.commands.iter().filter(|c| matches!(c, Command::Path(..))).count(), 3);
    Ok(())
}

#[test]
fn revisions_share_a_symbol_by_address_and_correction_and_reposition_it_after_plate_fit() -> Result<()> {
    let mut resource = poster();
    resource["video"]["url"] = "https://example.org/sea".into();
    let first = compose(resource, json!({"plate":"bleed"}))?;
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, ROMAN)?;
    }
    let document = first.document();
    let again = engine.compose(document)?;
    let qr = movie(&first).qr.as_ref().unwrap();
    let same = movie(&again).qr.as_ref().unwrap();
    assert!(Arc::ptr_eq(&qr.symbol, &same.symbol));
    let bounds = art(&first).1.bounds;
    assert!((bounds.width - qr.rect.right() - 3. * 72. / 25.4).abs() < 1e-8);
    assert!((bounds.height - qr.rect.bottom() - 3. * 72. / 25.4).abs() < 1e-8);
    let mut config = document.config().clone();
    config["videoStyle"] = json!({"qr":{"errorCorrection":"H","size":{"unit":"pt","value":12}}});
    let changed = engine.compose(&document.with_config(config)?)?;
    let second = movie(&changed).qr.as_ref().unwrap();
    assert!(!Arc::ptr_eq(&qr.symbol, &second.symbol));
    assert_eq!(second.symbol.correction(), Correction::H);
    assert_eq!(second.rect.width, 12.);
    assert!(qr.rect.width > second.rect.width);
    Ok(())
}

#[test]
fn a_large_address_costs_one_display_command_and_replay_stops_on_error() -> Result<()> {
    let url = format!("https://example.test/{}", "a".repeat(2200));
    let view = compose(json!({"kind":"video","video":{"source":"file","url":url}}), json!({"position":"here"}))?;
    let qr = movie(&view).qr.as_ref().unwrap();
    let list = view.display_list(0)?;
    let mut codes = list.commands.iter().filter_map(|op| match op {
        Command::Qr(ink) => Some(*ink),
        _ => None,
    });
    let ink = codes.next().unwrap();
    assert!(codes.next().is_none());
    assert!(std::ptr::eq(ink.symbol, qr.symbol.as_ref()));
    assert!(qr.symbol.version() >= 39);
    let count = qr.runs().count();
    assert!(count > 5000 && list.commands.len() < 100);
    assert!(ink.rectangles().eq(qr.runs().map(|r| r.translate(qr.rect.origin()))));
    let mut calls = 0;
    let stopped = Command::Qr(ink).expand_qr(|part| {
        calls += 1;
        assert!(matches!(part, Command::Path(postext_engine::Path::Rect(_), _)));
        if calls == 5 { Err("stop") } else { Ok(()) }
    });
    assert_eq!(stopped, Err("stop"));
    assert_eq!(calls, 5);
    let mut commands = 0;
    list.replay_expanded(|op| {
        assert!(!matches!(op, Command::Qr(_)));
        commands += 1;
        Ok::<_, postext_engine::Error>(())
    })?;
    assert_eq!(commands, list.commands.len() - 1 + count);
    Ok(())
}
