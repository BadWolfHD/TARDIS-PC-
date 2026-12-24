//! Lavori lunghi in sottofondo (controlli di Windows, installazione di aggiornamenti): se ne fa uno alla volta.

use crate::db::now_ms;
use anyhow::{bail, Result};
use std::sync::{Arc, Mutex, MutexGuard};

/// Il lavoro in corso: id e inizio (ms).
#[derive(Clone, Default)]
pub(super) struct Jobs(Arc<Mutex<Option<(String, i64)>>>);

/// Il posto occupato da un lavoro. Si libera da solo quando esce di scena, anche se il lavoro finisce con un errore.
pub(super) struct JobGuard(Jobs);

impl Jobs {
    fn lock(&self) -> MutexGuard<'_, Option<(String, i64)>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Controlla che non ci sia altro in corso e occupa il posto, in un solo passo: due richieste vicine non passano entrambe.
    pub fn reserve(&self, id: &str) -> Result<JobGuard> {
        let mut cur = self.lock();
        if cur.is_some() {
            bail!("C'è già un lavoro in corso: aspetta che finisca.");
        }
        *cur = Some((id.to_string(), now_ms()));
        Ok(JobGuard(self.clone()))
    }

    pub fn since(&self, id: &str) -> Option<i64> {
        self.lock().as_ref().filter(|(j, _)| j == id).map(|(_, t)| *t)
    }

    pub fn busy(&self) -> bool {
        self.lock().is_some()
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        *self.0.lock() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_job_at_a_time_and_the_place_is_always_released() {
        let jobs = Jobs::default();
        let wins: Vec<Option<JobGuard>> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..8)
                .map(|i| {
                    let j = jobs.clone();
                    sc.spawn(move || j.reserve(&format!("j{i}")).ok())
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert_eq!(wins.iter().flatten().count(), 1);
        assert!(jobs.busy());
        drop(wins);
        assert!(!jobs.busy());
        let j = jobs.clone();
        let r = std::thread::spawn(move || {
            let _g = j.reserve("x").unwrap();
            panic!("il lavoro si interrompe");
        })
        .join();
        assert!(r.is_err());
        let g = jobs.reserve("y").unwrap();
        assert!(jobs.since("y").is_some() && jobs.since("x").is_none());
        drop(g);
    }
}
