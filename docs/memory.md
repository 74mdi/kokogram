# Server memory use

Measured on 2026-11-30 on a 4 core Linux box with 8 GB RAM, Bun 1.4.5, server from main
(v0.5.0 plus docs), an empty database, bound to localhost, nothing connected.

| Time after start | Resident memory (VmRSS) |
| --- | --- |
| 4 s | 31.9 MB |
| 34 s | 31.9 MB |
| 84 s | 31.9 MB (peak 32.7 MB) |

A second server that had run for hours with four test users, picture messages and a few
reconnects showed 50.2 MB resident now and a peak of 69.2 MB.

How: start the server, read `VmRSS` and `VmHWM` from `/proc/<pid>/status`. One run, one
machine. It is the whole process, including the Bun runtime. It says nothing about load
with many users, which was not measured.
