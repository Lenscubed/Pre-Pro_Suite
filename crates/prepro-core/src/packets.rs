//! Location packets (pro tool): everything about one place in one handout:
//! address, contact, parking, permit, directions, a map link, the shoot
//! days there and the team's reference photos.

use serde::{Deserialize, Serialize};

use crate::board::BoardStrip;
use crate::images::RefImage;
use crate::people::{Location, set_key};
use crate::workspace::Workspace;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacketDay {
    /// "Day 3", or "2nd unit day 1".
    pub label: String,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocationPacket {
    pub location: Location,
    /// Shoot days with a scene there, in schedule order.
    pub days: Vec<PacketDay>,
    /// Reference photos that are on this computer.
    pub photos: Vec<RefImage>,
}

impl Workspace {
    /// Packets for every location, or only for `set` when given.
    pub fn location_packets(&self, set: Option<&str>) -> Vec<LocationPacket> {
        let board = self.board();
        self.locations()
            .into_iter()
            .filter(|l| set.is_none_or(|s| set_key(s) == l.set))
            .map(|l| {
                let days = board
                    .days
                    .iter()
                    .filter(|d| {
                        d.strips.iter().any(|s| {
                            matches!(s, BoardStrip::Scene { scene } if set_key(&scene.set) == l.set)
                        })
                    })
                    .map(|d| PacketDay {
                        label: d.label(),
                        date: d.date.clone(),
                    })
                    .collect();
                let photos = self
                    .reference_images(Some(&format!("location:{}", l.set)))
                    .into_iter()
                    .filter(|i| i.available)
                    .collect();
                LocationPacket {
                    location: l,
                    days,
                    photos,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathers_days_and_photos() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::create(dir.path().join("p"), "T").unwrap();
        ws.import_script("INT. BUS - NIGHT\n\nHi.\n\nEXT. ROAD - DAY\n\nBye.\n", "s")
            .unwrap();
        ws.add_shoot_day("2027-01-04").unwrap();
        let b = ws.board();
        ws.move_strip(&b.unscheduled[0].sid, Some(b.days[0].id), 0)
            .unwrap();
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
        ws.add_reference_image("location:BUS", png, "bus.png", "Jo")
            .unwrap();
        let all = ws.location_packets(None);
        assert_eq!(all.len(), 2);
        let bus = ws.location_packets(Some("bus"));
        assert_eq!(bus.len(), 1);
        assert_eq!(
            bus[0].days,
            [PacketDay {
                label: "Day 1".into(),
                date: "2027-01-04".into()
            }]
        );
        assert_eq!(bus[0].photos.len(), 1);
        assert!(ws.location_packets(Some("ROAD"))[0].days.is_empty());
    }
}
