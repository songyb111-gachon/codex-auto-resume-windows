//! What the page takes from a status and from the reads its two cards ask for. Nothing older than what a card says now.
use super::*;

impl Settings {
    pub(super) fn hear(&mut self, d: &Data) {
        if let Some(status) = d.status.as_ref().map(|s| s.as_map()) {
            let news = self.status != Some(d.heard.status);
            if news || self.untold {
                self.untold = false;
                let sent = self.saving.as_ref().is_some_and(|s| s.startup.is_some());
                self.model.know(status, sent);
            }
            if news {
                self.status = Some(d.heard.status);
                let power = self.power.status(status);
                let homes = self.homes.status(status);
                self.card |=
                    (power && d.section == "general") || (homes && d.section == "advanced");
            }
        }
        // Failed visits retain the cached answer. Only a fresh success can
        // supersede a newer arm/disarm reread, even if its bytes match the cache.
        if !d.loading(Read::Power)
            && self.power_generation != Some(d.power_generation)
            && let Some(options) = d.results.get(&Read::Power)
        {
            self.power_generation = Some(d.power_generation);
            self.power.options(options);
            self.power_since = d.heard.asked;
            self.card |= d.section == "general"
        }
        // The countdown, and an action turned off elsewhere: the status an open page asks for every five seconds.
        if let Some((asked, status)) = &d.heard.poll
            && *asked > self.power_since
            && self.power.settled()
        {
            self.power_since = *asked;
            self.card |= self.power.status(status.as_map()) && d.section == "general"
        }
        // The same rule: what the card has taken since is newer than an answer that was kept.
        if self.homes_generation != Some(d.homes_generation)
            && let Some(suggestion) = d.results.get(&Read::Homes)
        {
            self.homes_generation = Some(d.homes_generation);
            self.homes.suggest(suggestion);
            self.card |= d.section == "advanced"
        }
    }
}
