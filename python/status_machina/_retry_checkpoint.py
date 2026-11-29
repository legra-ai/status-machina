"""Typed caller-owned wait checkpoints, without native handles or I/O."""
from __future__ import annotations

from collections.abc import Hashable
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, Generic

from typing_extensions import TypeVar

if TYPE_CHECKING:
    from .retry import WakeIntent

InstanceT = TypeVar("InstanceT", bound=Hashable, default=Hashable)
OperationT = TypeVar("OperationT", bound=Hashable, default=Hashable)
PayloadT = TypeVar("PayloadT", default=Any)

@dataclass(frozen=True)
class RetryWaitRecord(Generic[InstanceT, OperationT, PayloadT]):
    """An accepted intent and its local scheduler acknowledgement."""
    intent: WakeIntent[InstanceT, OperationT, PayloadT]
    registered: bool

@dataclass(frozen=True)
class RetryWaitSnapshot(Generic[InstanceT, OperationT, PayloadT]):
    """Complete caller-owned state, including the counter when entries are empty.

    Payloads are shared without copying. The caller owns encoding and storage,
    keeps a single authoritative owner, and reconciles external registrations.
    No callback or effect is replayed by checked restoration.
    """
    instance: InstanceT
    generation: int
    capacity: int
    # bounded: export includes at most capacity (<=4096) records; restore checks.
    entries: tuple[RetryWaitRecord[InstanceT, OperationT, PayloadT], ...]
