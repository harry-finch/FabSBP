# V2xx research checklist

## Hardware identity

Record:

- board marking/model,
- serial number if non-sensitive/useful,
- firmware version,
- USB VID/PID if visible,
- Windows device identity,
- driver files/vendor,
- physical I/O configuration.

## Host software

Record:

- SB3 version,
- executable architecture,
- relevant DLLs,
- configured controller mode,
- COM/USB interfaces,
- whether traffic appears serial, HID, bulk USB, or mediated by a library.

## Protocol evidence

For each observed exchange capture:

- timestamp,
- initiating action,
- raw request,
- raw response,
- repeated observations,
- side effects,
- confidence.

## Buffer questions

Determine where possible:

- maximum buffered commands/motions,
- ACK timing,
- execution/completion notification,
- sequence IDs,
- retransmission behavior,
- disconnect/ramp-down behavior,
- status polling,
- live/current position reporting,
- pause/hold semantics and buffer drain behavior,
- dynamic feed override semantics, range, timing, and acknowledgement.

## Safety

If an experiment may move an axis or affect an output, it belongs in a later explicitly authorized hardware milestone.
