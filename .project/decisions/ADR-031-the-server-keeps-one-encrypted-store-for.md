---
id: ADR-031
title: The server keeps one encrypted store for each user and one central database
status: accepted
date: 2026-12-06
tags: [server, store, sync]
superseded_by:
files: []
---

## Context
ADR-027 gave the server one SQLite database. F029 and F030 built it: it holds the accounts, the tokens, and the audit log. The notes are not on the server yet, so the place of the notes is still open. On 2026-12-06 the owner asked if one file for each user or PostgreSQL is better for many users. Three facts decide it. First, the merge of ADR-004 takes back and applies again each move that is newer than a late move: 167 ms for about 10,000 moves in the spike. In one store for all users, a device that was offline for a week makes each user wait for that replay. Second, SQLite has one write lock for each file, so a large import of one user stops the writes of all users. Third, a search in one store reads the hits of all users before the filter of F028 removes them. PostgreSQL needs a second implementation of the move log, the replay, and the search, and that implementation must agree with the core on each client. It also ends the one static binary of ADR-027. F028 made the note the unit of sync: a batch has the changes of one note, and an item that comes into a note brings its items and its text. So the notes of two users do not need one tree.

## Decision
- This decision replaces the line Store of ADR-027. Each other line of ADR-027 holds.
- The central database server.db stays as it is: accounts, sign-in data, tokens, the audit log, and the keys of the attachments. It also gets the directory of the notes: for each note the owner, and for each share the member and the role (ADR-029).
- Each user has one store of the core, a file of its own in the data directory. It holds the notes that the user owns, with their items, text, move log, and search index, and the personal data of the user for each note that the user can read.
- A shared note is in the store of its owner only. The server checks the right in the central database and gives the batch of a member to the store of the owner.
- A move of an item between notes of two owners goes as two batches, one for each store. The server checks the right for both notes before it merges one of them. The two merges are not one transaction. A batch that came before changes nothing, so the client sends both again after a failure.
- A search of a user runs on the store of the user, and with a filter of notes on each store that shares a note with the user.
- Each store is encrypted as a whole with SQLCipher. Its key comes from the master key and the id of the user (HKDF). The core gets a build option for SQLCipher and takes the key at open. The clients keep the build with no encryption.
- The server keeps a limited number of stores open and closes the store that was not used for the longest time. All writes to one store go through one owner of that store.
- The server deletes the account of a user with its file. The command for the master key writes each store with its new key.
- The server uses SQLite only. PostgreSQL is not planned.

## Consequences
A late move, a large import, and a search of one user cost time only in the store of that user and in the notes that the user shares. A backup and a restore of one user is one file. The server stays one binary on one machine. The core needs two changes: the SQLCipher option, and a way to run with no thread of its own for each open store. A user with shares from many owners makes a search open many stores, so the server limits the open stores and the time of one search. A move between two owners can stop after the first store. Then the item is gone from one note and not yet in the other, until the client sends the batches again. The server must log this state. Versions (F034) are for each note and live in the store of the owner. An MCP endpoint (F035) with shared notes in its scope works on more than one store. The move of a note to a new owner is a copy to a different store and is not planned. If one machine is too small, the next step is to put the stores of different users on different machines, not a different database.
