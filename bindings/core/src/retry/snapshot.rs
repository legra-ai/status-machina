//! Bounded typed transport for caller-owned native wait checkpoints.
use std::fmt;

use serde::de::{
    self,
    SeqAccess,
    Visitor,
};
use serde::{
    Deserialize,
    Serialize,
};
use status_machina::{
    RetryWaitRecord,
    RetryWaits,
    WaitCorrelation,
};

use super::failure::{
    Failure,
    parse,
};
use super::ids::{
    Owner,
    RetryIds,
};
use super::time::InstantValue;
use super::waits::Waits;

/// One checkpointed intent; `owner` is compared in the language adapter.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WaitRecord {
    pub owner: bool,
    pub operation: u32,
    pub generation: String,
    pub deadline: InstantValue,
    pub registered: bool,
}
/// Complete bounded wait checkpoint, without language-owned payloads.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub capacity: usize,
    pub generation: String,
    #[serde(deserialize_with = "records")]
    // bounded: deserialization rejects record4097 before accumulating it.
    pub entries: Vec<WaitRecord>,
}
fn records<'de, D: de::Deserializer<'de>>(deserializer: D) -> Result<Vec<WaitRecord>, D::Error> {
    struct Records;
    impl<'de> Visitor<'de> for Records {
        type Value = Vec<WaitRecord>;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("at most4096 wait records")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Self::Value, A::Error> {
            // bounded: at most4096 accepted records, irrespective of size hint.
            let mut records = Vec::new();
            while let Some(record) = sequence.next_element()? {
                if records.len() == 4096 {
                    return Err(de::Error::custom("wait checkpoint exceeds4096 entries"));
                }
                records.push(record);
            }
            Ok(records)
        }
    }
    deserializer.deserialize_seq(Records)
}
fn generation(value: &str) -> Result<u64, Failure> {
    value.parse().map_err(|_| {
        Failure::range(
            "generation",
            "a generation must be an integer in0..=u64::MAX",
        )
    })
}
impl Waits {
    /// Export local state without copying language-owned payloads.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let snapshot = self.waits.clone().into_snapshot();
        Snapshot {
            capacity: snapshot.capacity(),
            generation: snapshot.generation().to_string(),
            // bounded: the kernel checkpoint contains at most4096 records.
            entries: snapshot
                .entries()
                .map(|entry| {
                    let intent = entry.intent();
                    WaitRecord {
                        owner: true,
                        operation: intent
                            .correlation()
                            .operation()
                            .expect("accepted operations are interned"),
                        generation: intent.correlation().generation().to_string(),
                        deadline: InstantValue::from_system_time(intent.deadline()),
                        registered: entry.registered(),
                    }
                })
                .collect(),
        }
    }
    /// Restore a complete checked checkpoint without scheduling anything.
    ///
    /// # Errors
    /// Rejects malformed, unrepresentable, over-capacity or inconsistent state.
    pub fn restore(source: &str) -> Result<Self, Failure> {
        let snapshot: Snapshot = parse(source)?;
        let counter = generation(&snapshot.generation)?;
        // bounded: the transport decoder accepts at most4096 records.
        let entries = snapshot
            .entries
            .into_iter()
            .map(|entry| {
                Ok(RetryWaitRecord::new(
                    WaitCorrelation::<RetryIds>::new(
                        if entry.owner {
                            Owner::This
                        } else {
                            Owner::Other
                        },
                        Some(entry.operation),
                        generation(&entry.generation)?,
                    ),
                    entry.deadline.to_system_time("deadline")?,
                    (),
                    entry.registered,
                ))
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        Ok(Self {
            waits: RetryWaits::restore(Owner::This, counter, snapshot.capacity, entries)
                .map_err(|error| Failure::waits(error, Some(snapshot.capacity)))?,
            capacity: Some(snapshot.capacity),
        })
    }
}
