//! 와이드 키 GIF 불러오기. 변환은 배경 스레드에서 하고, 끝난 결과가 지금 원하는 대상과
//! 같을 때만 반영한다. 대상은 활성 프로필, 파일 이름, 대시보드의 파일 교체 번호다.

use crate::app::App;
use crate::dashboard::MediaFiles;
use crate::features::wide_gif::{Failure, Loaded};
use crate::integrations::wide_gif;
use std::sync::{
    mpsc::{channel, Receiver, Sender},
    Arc,
};

type Key = (String, String, u64);

pub(super) struct Media {
    files: Arc<MediaFiles>,
    pending: Option<Key>,
    send: Sender<Loaded>,
    recv: Receiver<Loaded>,
}

fn key(loaded: &Loaded) -> (&str, &str, u64) {
    (&loaded.profile, &loaded.file, loaded.generation)
}

impl Media {
    pub(super) fn new(files: Arc<MediaFiles>) -> Self {
        let (send, recv) = channel();
        Self {
            files,
            pending: None,
            send,
            recv,
        }
    }

    /// 끝난 결과를 반영하고, 원하는 GIF가 바뀌었으면 다시 불러온다. 다시 그려야 하면 `true`.
    pub(super) fn sync(&mut self, app: &mut App) -> bool {
        let mut dirty = false;
        while let Ok(loaded) = self.recv.try_recv() {
            let (profile, file, number) = key(&loaded);
            if self
                .pending
                .as_ref()
                .is_some_and(|(p, f, n)| (p.as_str(), f.as_str(), *n) == (profile, file, number))
            {
                self.pending = None;
            }
            if app.wide_gif_wanted() == Some((profile, file))
                && number == self.files.generation(profile)
            {
                if let Err(failure) = &loaded.result {
                    eprintln!(
                        "warning: wide key GIF of profile {profile} unavailable ({failure:?}); showing the clock"
                    );
                }
                app.data.wide_gif = Some(loaded);
                dirty = true;
            }
        }
        let Some((profile, file)) = app.wide_gif_wanted() else {
            // Free the frames once no profile shows them.
            return app.data.wide_gif.take().is_some() || dirty;
        };
        let generation = self.files.generation(profile);
        let wanted = (profile, file, generation);
        let loaded = app.data.wide_gif.as_ref().is_some_and(|l| key(l) == wanted);
        let pending = self
            .pending
            .as_ref()
            .is_some_and(|(p, f, n)| (p.as_str(), f.as_str(), *n) == wanted);
        if !loaded && !pending {
            let (profile, file) = (profile.to_owned(), file.to_owned());
            self.pending = Some((profile.clone(), file.clone(), generation));
            let path = self.files.store().map(|store| store.file(&profile, &file));
            let send = self.send.clone();
            std::thread::spawn(move || {
                let result = match path {
                    Some(Ok(path)) => wide_gif::load(&path)
                        .and_then(|c| c.into_animation().ok_or(Failure::Missing)),
                    _ => Err(Failure::Missing),
                };
                let _ = send.send(Loaded {
                    profile,
                    file,
                    generation,
                    result,
                });
            });
        }
        dirty
    }
}
