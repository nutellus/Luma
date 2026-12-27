// Luma desktop lifecycle, activity-aware rendering and deadline management.
// This is included in app.rs to keep the details private to the panel library.
use smooth_core::deadlines::Deadlines;
impl Tick {
    fn allowed(self, asleep: bool) -> bool {
        // Keep ownership, recovery, task completion and input responsive. Paused jobs
        // retain a single deadline, so resuming does not replay missed ticks.
        !asleep
            || !matches!(
                self,
                Self::Layout
                    | Self::Stats
                    | Self::Agents
                    | Self::Apps
                    | Self::Limits
                    | Self::Weather
                    | Self::Calendars
                    | Self::Github
                    | Self::Rescan
                    | Self::Tip
                    | Self::Reveal
                    | Self::Restyle
                    | Self::Material
                    | Self::Backdrop
                    | Self::Files
                    | Self::Hop
            )
    }
}
impl App {
    pub fn mount(&mut self) -> Result<()> {
        self.look();
        self.arrived();
        self.windows();
        self.build()?;
        if !self.run.trial && !self.run.hands_off {
            self.st.rescue = win::rescue_key(self.link_host(), true);
        }
        self.update_clipboard();
        self.listen_to_notifications();
        self.take_over();
        wins::watch(self.link.post(Msg::Windows));
        os::privacy::watch(self.link.post(Msg::InUse));
        os::apps::watch(self.link.post(|_| Msg::AppsChanged));
        self.look_around();
        self.wallpaper();
        if self.game {
            self.after(Tick::Apps, 1)
        } else {
            self.refresh_apps()
        }
        for (job, ms) in [(Tick::Minute, 0), (Tick::Look, 2000), (Tick::Limits, 1300), (Tick::Weather, 1700), (Tick::Calendars, 1900), (Tick::Github, 2100), (Tick::Agents, 2300)] {
            self.after(job, ms)
        }
        if !self.game && !self.run.hands_off && !self.st.cfg.general.welcomed {
            self.open(What::Welcome(0), None, None)
        }
        Ok(())
    }
    fn update_clipboard(&mut self) {
        self.clip_epoch = self.clip_epoch.wrapping_add(1);
        let on = self.st.cfg.feeds.clipboard && !self.run.hands_off && !self.game && self.visible;
        os::clipboard::watch(self.link_host(), on)
    }
    fn listen_to_notifications(&mut self) {
        let enabled = self.st.cfg.home.notifications && !self.run.hands_off;
        if enabled && !self.game && self.visible {
            self.to.notes = notify::start(self.link.post(Msg::Notes));
        } else {
            // Dropping the sender also stops the WinRT worker.
            self.to.notes = std::sync::mpsc::channel().0;
            if !enabled {
                self.st.notes.clear();
                self.st.code = None;
                self.st.toast = None;
                self.st.icons.borrow_mut().retain(|k, _| !k.starts_with(FACE));
            }
        }
    }
    pub fn unmount(&mut self) {
        if self.st.rescue {
            win::rescue_key(self.link_host(), false);
        }
        self.keep_timer();
        self.leave();
    }
    pub fn closing(&self) -> bool {
        self.quit
    }
    pub fn at(&mut self, t: Tick, due: Instant) {
        self.timers.schedule(t, due, false)
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms))
    }
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.timers.schedule(t, Instant::now() + Duration::from_millis(ms), true)
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.cancel(t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.pending(t)
    }

    /// Legacy profiles may keep the other monitors active during a video.
    fn asleep(&self) -> bool {
        self.game || !self.visible || !self.screens.is_empty() && self.screens.iter().all(|s| self.covered.contains(&s.m.id))
    }
    pub fn process_events(&mut self, budget: usize) -> bool {
        let mut ui = 0;
        while ui < budget {
            let Some(event) = win::next() else { break };
            self.event(event);
            ui += 1;
        }
        self.link.awake();
        let mut results = 0;
        while results < budget {
            let Ok(event) = self.rx.try_recv() else { break };
            self.message(event);
            results += 1;
        }
        let now = Instant::now();
        for _ in 0..32 {
            let asleep = self.asleep();
            let Some(job) = self.timers.pop(now, |t| t.allowed(asleep)) else { break };
            self.tick(job);
        }
        ui == budget || results == budget
    }

    pub fn commit(&mut self) -> Option<Instant> {
        let asleep = self.asleep();
        if asleep {
            // Dormant surfaces must not submit compositor frames, even if an audio
            // session, the tray or a media player keeps publishing changes.
            if self.listening {
                audio::stop_listening();
                self.listening = false;
            }
            self.cancel(Tick::Stats);
            self.cancel(Tick::Layout);
            self.cancel(Tick::Second);
            if let Some(timer) = self.st.timer.as_ref().filter(|t| t.paused.is_none()) {
                self.at(Tick::Second, timer.ends);
            }
        } else if self.dirty != 0 {
            self.aside();
            let mask = std::mem::take(&mut self.dirty);
            self.refresh(mask);
        }
        let deadline = self.timers.next_active(|t| t.allowed(asleep));
        if asleep {
            return deadline;
        }
        let now = Instant::now();
        self.screens.iter_mut().filter_map(|s| s.tick(now)).chain(deadline).min()
    }
}

#[cfg(test)]
mod activity_tests {
    use super::*;
    #[test]
    fn idle_mode_preserves_user_deadlines_and_recovery() {
        for t in [Tick::Second, Tick::Minute, Tick::Look, Tick::Save, Tick::Cover, Tick::Display] {
            assert!(t.allowed(true));
        }
        for t in [
            Tick::Layout,
            Tick::Material,
            Tick::Backdrop,
            Tick::Restyle,
            Tick::Agents,
            Tick::Stats,
            Tick::Rescan,
            Tick::Files,
            Tick::Hop,
            Tick::Weather,
            Tick::Github,
            Tick::Calendars,
            Tick::Limits,
            Tick::Apps,
        ] {
            assert!(t.allowed(false));
            assert!(!t.allowed(true));
        }
    }
}
