# NLT Bible Verse & Audio Recording API Spec

All verse endpoints operate exclusively on the **NLT (New Living Translation)** Bible. Write/feedback endpoints require an authenticated user (`HttpOnly` session cookie; `401 Unauthorized` if not signed in) and track actions per user.

## Authentication (Username/Password + Session Cookie)

- **`POST /api/auth/register`**
  - **Description:** Register a new account with required profile details, hash the password, and set an `HttpOnly` session cookie.
  - **Request:** `{ "username": "...", "password": "...", "name": "...", "gender": "male", "country": "United States" }` *(all fields required)*
  - **Response (`201 Created`):** `{ "id": "<user_id>", "username": "...", "role": "user" }`

- **`POST /api/auth/login`**
  - **Description:** Verify `username` and `password` and set an `HttpOnly` session cookie.
  - **Request:** `{ "username": "...", "password": "..." }`
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "...", "role": "user" }`

- **`GET /api/auth/me`** *(Auth required)*
  - **Description:** Returns the currently authenticated user's full profile and role, or `401 Unauthorized` if not logged in.
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "...", "role": "user", "name": "...", "gender": "male", "country": "US" }`

- **`POST /api/auth/logout`**
  - **Description:** Clears the user's session cookie.
  - **Response (`204 No Content`):** Empty body.

## User Profiles

- **`PATCH /api/profile`** *(Auth required)*
  - **Description:** Set or update the logged-in user's profile fields (`gender` accepts `"male"` or `"female"`).
  - **Request:** `{ "name": "...", "gender": "male", "country": "US" }` *(all fields optional)*
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "...", "role": "user", "name": "...", "gender": "male", "country": "US" }`

- **`GET /api/users/{user_id}`**
  - **Description:** Retrieve a user's public profile (`username` is private and omitted).
  - **Response (`200 OK`):** `{ "id": "<user_id>", "name": "...", "gender": "male", "country": "US" }`

- **`GET /api/profile/recordings`** *(Auth required)*
  - **Description:** List recordings submitted by the logged-in user, including their review status (`pending`, `accepted`, `rejected`) and optional `rejection_reason`. Supports pagination (`?limit=20&offset=0`) and optional status filter (`?status=pending|accepted|rejected`).
  - **Response (`200 OK`):** `{ "items": [{ "id": "<recording_id>", "book": "...", "chapter": 1, "verse": 1, "text": "...", "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "status": "pending", "rejection_reason": null, "likes": 0, "dislikes": 0, "created_at": "..." }], "total": 1 }`

## Verses & Streaming

- **`GET /api/verses/stream`**
  - **Type:** Server-Sent Events (`text/event-stream`)
  - **Description:** Single shared broadcast live view that streams verses sequentially from Genesis 1:1 through Revelation, looping back to Genesis 1:1 indefinitely. The event payload is identical for all connected clients. Active connections are counted as online users. When a client is authenticated, each emitted verse increments that user's per-verse listen count on the server. Uses two-state timing:
    - **No accepted recordings:** Sends `"recording": null` and waits the backend's constant default duration (`1s`) before advancing.
    - **Has accepted recordings:** Selects one **accepted** recording at random, includes it in the payload, and waits for that recording's `duration_ms` before advancing.
  - **Event payload:** `{ "book": "Genesis", "chapter": 1, "verse": 1, "text": "...", "elapsed_ms": 1200, "duration_ms": 4200, "recording": { "id": "<recording_id>", "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "likes": 3, "dislikes": 0, "reader": { "id": "<user_id>", "name": "...", "gender": "male", "country": "US" } } }` *(for verses without a recording, `"recording": null, "duration_ms": 1000`, and `elapsed_ms` is still included)*

- **`GET /api/verses/books`**
  - **Description:** Retrieve the canonical list of NLT Bible books with their chapter counts and per-chapter verse counts for navigation.
  - **Response (`200 OK`):** `[{ "book": "Genesis", "chapters": [31, 25, 24, ...] }]`

- **`GET /api/verses/{book}/{chapter}/{verse}`**
  - **Description:** Look up a single NLT verse by book, chapter, and verse number along with its accepted `recording_count` and total `listen_count`.
  - **Response (`200 OK`):** `{ "book": "John", "chapter": 3, "verse": 16, "text": "...", "recording_count": 7, "listen_count": 42 }`

- **`GET /api/verses/{book}/{chapter}`**
  - **Description:** Browse all NLT verses in a chapter along with each verse's accepted `recording_count`.
  - **Response (`200 OK`):** `{ "book": "John", "chapter": 3, "verses": [{ "verse": 1, "text": "...", "recording_count": 2 }] }`

- **`GET /api/verses/unrecorded/random`**
  - **Description:** Retrieve a random NLT verse that currently has `0` accepted recordings (`404` if all verses are recorded).
  - **Response (`200 OK`):** `{ "book": "Leviticus", "chapter": 4, "verse": 12, "text": "..." }`

## Audio Recordings

- **`POST /api/verses/{book}/{chapter}/{verse}/recordings`** *(Auth required)*
  - **Description:** Submit an audio recording for a specific verse, attributed to the logged-in user. Starts with `status: "pending"` until reviewed and accepted by an admin.
  - **Constraints:** Accepts `audio/webm` only, maximum file size `5 MB`, and maximum duration of `60000 ms` (1 minute), validated server-side.
  - **Request:** `multipart/form-data` with `audio` file field.
  - **Response (`201 Created`):** `{ "id": "<recording_id>", "user_id": "<user_id>", "book": "...", "chapter": 1, "verse": 1, "duration_ms": 4200, "status": "pending", "created_at": "..." }`

- **`GET /api/verses/{book}/{chapter}/{verse}/recordings/random`**
  - **Description:** Retrieve a random **accepted** recording for the given verse (returns a different random pick across calls when multiple exist; `404` if none). Includes `user_vote` (`"like"`, `"dislike"`, or `null`) for the current user and `reader` attribution.
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "book": "...", "chapter": 1, "verse": 1, "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "likes": 0, "dislikes": 0, "user_vote": null, "reader": { "id": "<user_id>", "name": "...", "gender": "male", "country": "US" } }`

- **`GET /api/recordings/feed`**
  - **Description:** Public feed view of `pending` and `accepted` recordings, so users can listen and like, dislike, or report them (`rejected` recordings are excluded). Supports pagination (`?limit=20&offset=0`) and sorting (`?sort=newest|most_liked`).
  - **Response (`200 OK`):** `{ "items": [{ "id": "<recording_id>", "book": "...", "chapter": 1, "verse": 1, "text": "...", "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "likes": 0, "dislikes": 0, "reports": 0, "user_vote": null, "reader": { "id": "<user_id>", "name": "...", "gender": "male", "country": "US" }, "created_at": "..." }], "total": 1 }`

- **`GET /api/recordings/{recording_id}/audio`**
  - **Description:** Stream or download the raw audio file for a recording. Supports HTTP `Range` requests (`Accept-Ranges: bytes`, `206 Partial Content`) for seeking. `rejected` recordings are only accessible to the recording's owner or an admin (`403 Forbidden` otherwise).
  - **Response (`200 OK` / `206 Partial Content`):** Audio binary stream (`audio/webm`).

- **`DELETE /api/recordings/{recording_id}`** *(Auth required)*
  - **Description:** Delete a recording (allowed only for the recording's owner or an admin; `403 Forbidden` otherwise).
  - **Response (`204 No Content`):** Empty body.

## Moderation & Feedback

*(Applies to `pending` and `accepted` recordings in the feed view and `accepted` recordings in the live view.)*

- **`POST /api/recordings/{recording_id}/like`** *(Auth required)*
  - **Description:** Like a recording (tracked per user; prevents duplicate likes and switches from dislike if present).
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "likes": 1, "dislikes": 0, "user_vote": "like" }`

- **`POST /api/recordings/{recording_id}/dislike`** *(Auth required)*
  - **Description:** Dislike a recording (tracked per user; prevents duplicate dislikes and switches from like if present).
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "likes": 0, "dislikes": 1, "user_vote": "dislike" }`

- **`DELETE /api/recordings/{recording_id}/vote`** *(Auth required)*
  - **Description:** Remove the logged-in user's existing like or dislike on a recording.
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "likes": 0, "dislikes": 0, "user_vote": null }`

- **`POST /api/recordings/{recording_id}/report`** *(Auth required)*
  - **Description:** Report a recording for review (tracked per user to prevent duplicate reports).
  - **Request (optional JSON):** `{ "reason": "..." }`
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "reported": true }`

## Admin / Recording Review *(Auth + Admin role required; `403 Forbidden` otherwise)*

- **`GET /api/admin/recordings`**
  - **Description:** List submitted recordings for review. Supports pagination (`?limit=20&offset=0`), filtering by status (`?status=pending|accepted|rejected`, defaults to `pending`), minimum feedback thresholds (`?min_likes=...&min_dislikes=...&min_reports=...`), and sorting (`?sort=newest|oldest|likes_desc|dislikes_desc|reports_desc`). Includes verse `text` for accuracy verification.
  - **Response (`200 OK`):** `{ "items": [{ "id": "<recording_id>", "user_id": "<user_id>", "book": "...", "chapter": 1, "verse": 1, "text": "...", "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "status": "pending", "likes": 4, "dislikes": 1, "reports": 0, "created_at": "..." }], "total": 1 }`

- **`POST /api/admin/recordings/{recording_id}/accept`**
  - **Description:** Accept a pending recording so it becomes active in the live view and random verse lookups.
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "status": "accepted" }`

- **`POST /api/admin/recordings/{recording_id}/reject`**
  - **Description:** Reject a recording so it is excluded from the feed, live view, and random verse lookups.
  - **Request (optional JSON):** `{ "reason": "..." }`
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "status": "rejected", "rejection_reason": "..." }`

- **`GET /api/admin/reports`**
  - **Description:** List recordings that have active user reports, including verse `text`, report counts, and reasons. Supports pagination (`?limit=20&offset=0`).
  - **Response (`200 OK`):** `{ "items": [{ "recording_id": "<recording_id>", "book": "...", "chapter": 1, "verse": 1, "text": "...", "audio_url": "/api/recordings/<recording_id>/audio", "reports": [{ "user_id": "<user_id>", "reason": "...", "created_at": "..." }] }], "total": 1 }`

- **`POST /api/admin/recordings/{recording_id}/dismiss-reports`**
  - **Description:** Dismiss active reports on a recording while keeping it in its current status.
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "reports_dismissed": true }`

- **`GET /api/admin/stream-timing`** & **`PUT /api/admin/stream-timing`**
  - **Description:** Get or update unrecorded verse pacing for the live stream (`mode`: `"wpm"` or `"fixed_seconds"`, `wpm`: `1..1000` defaulting to `120`, `fixed_seconds`: `1..300` defaulting to `1`).
  - **Request (`PUT`):** `{ "mode": "wpm", "fixed_seconds": 1, "wpm": 120 }`
  - **Response (`200 OK`):** `{ "mode": "wpm", "fixed_seconds": 1, "wpm": 120 }`

## Stats

- **`GET /api/stats`**
  - **Description:** Retrieve global stats including total **accepted** recordings, all-time `total_listens`, Bible coverage (`recorded_verses` vs `total_verses`), and actively online users (current SSE stream connections).
  - **Response (`200 OK`):** `{ "total_recordings": 1234, "total_listens": 5678, "recorded_verses": 850, "total_verses": 31102, "online_users": 42 }`

- **`GET /api/profile/stats`** *(Auth required)*
  - **Description:** Retrieve the logged-in user's aggregate activity stats: total recordings, unique verses recorded, total listens, unique listens, and total Bible verses.
  - **Response (`200 OK`):** `{ "total_recordings": 12, "unique_recordings": 9, "total_listens": 150, "unique_listens": 95, "total_verses": 31102 }`

- **`GET /api/profile/verses/{book}/{chapter}/{verse}/stats`** *(Auth required)*
  - **Description:** Retrieve the logged-in user's submitted recording count and live-feed listen count for a specific verse.
  - **Response (`200 OK`):** `{ "book": "John", "chapter": 3, "verse": 16, "recording_count": 2, "listen_count": 5 }`
