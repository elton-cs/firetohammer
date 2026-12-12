# NLT Bible Verse & Audio Recording API Spec

All verse endpoints operate exclusively on the **NLT (New Living Translation)** Bible. Write/feedback endpoints require an authenticated user (`HttpOnly` session cookie; `401 Unauthorized` if not signed in) and track actions per user.

## Authentication (Username/Password + Session Cookie)

- **`POST /api/auth/register`**
  - **Description:** Register a new account, hash the password, and set an `HttpOnly` session cookie.
  - **Request:** `{ "username": "...", "password": "..." }`
  - **Response (`201 Created`):** `{ "id": "<user_id>", "username": "..." }`

- **`POST /api/auth/login`**
  - **Description:** Verify `username` and `password` and set an `HttpOnly` session cookie.
  - **Request:** `{ "username": "...", "password": "..." }`
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "..." }`

- **`GET /api/auth/me`**
  - **Description:** Returns the currently authenticated user, or `401 Unauthorized` if not logged in.
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "..." }`

- **`POST /api/auth/logout`**
  - **Description:** Clears the user's session cookie.
  - **Response (`204 No Content`):** Empty body.

## User Profiles

- **`GET /api/profile`** *(Auth required)*
  - **Description:** Retrieve the logged-in user's profile.
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "...", "name": "...", "age": 25, "gender": "male", "country": "US" }`

- **`PATCH /api/profile`** *(Auth required)*
  - **Description:** Set or update the logged-in user's profile fields (`gender` accepts `"male"` or `"female"`).
  - **Request:** `{ "name": "...", "age": 25, "gender": "male", "country": "US" }` *(all fields optional)*
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "...", "name": "...", "age": 25, "gender": "male", "country": "US" }`

- **`GET /api/users/{user_id}`**
  - **Description:** Retrieve a user's public profile.
  - **Response (`200 OK`):** `{ "id": "<user_id>", "username": "...", "name": "...", "age": 25, "gender": "male", "country": "US" }`

## Verses & Streaming

- **`GET /api/verses/stream`**
  - **Type:** Server-Sent Events (`text/event-stream`)
  - **Description:** Live view that streams verses sequentially from Genesis 1:1 through Revelation, looping back to Genesis 1:1 indefinitely. Active connections are counted as online users. When the client is authenticated, each emitted verse increments that user's per-verse listen count. Uses two-state timing:
    - **No accepted recordings:** Sends `"recording": null` and waits the backend's constant default duration (`1s`) before advancing.
    - **Has accepted recordings:** Selects one accepted recording at random, includes it in the payload, and waits for that recording's `duration_ms` before advancing.
  - **Event payload:** `{ "book": "Genesis", "chapter": 1, "verse": 1, "text": "...", "duration_ms": 4200, "recording": { "id": "<recording_id>", "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200 } }` *(or `"recording": null, "duration_ms": 1000`)*

- **`GET /api/verses/{book}/{chapter}/{verse}`**
  - **Description:** Look up a single NLT verse by book, chapter, and verse number.
  - **Response (`200 OK`):** `{ "book": "John", "chapter": 3, "verse": 16, "text": "..." }`

## Audio Recordings

- **`POST /api/verses/{book}/{chapter}/{verse}/recordings`** *(Auth required)*
  - **Description:** Submit an audio recording for a specific verse, attributed to the logged-in user. Starts with `status: "pending"` until reviewed and accepted by an admin.
  - **Request:** `multipart/form-data` with `audio` file field.
  - **Response (`201 Created`):** `{ "id": "<recording_id>", "user_id": "<user_id>", "book": "...", "chapter": 1, "verse": 1, "duration_ms": 4200, "status": "pending", "created_at": "..." }`

- **`GET /api/verses/{book}/{chapter}/{verse}/recordings/random`**
  - **Description:** Retrieve a random **accepted** recording for the given verse (returns a different random pick across calls when multiple exist; `404` if none).
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "book": "...", "chapter": 1, "verse": 1, "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "likes": 0, "dislikes": 0 }`

- **`GET /api/recordings/{recording_id}/audio`**
  - **Description:** Stream or download the raw audio file for a recording.
  - **Response (`200 OK`):** Audio binary stream (`audio/*`).

## Moderation & Feedback

- **`POST /api/recordings/{recording_id}/like`** *(Auth required)*
  - **Description:** Like a recording (tracked per user; prevents duplicate likes and switches from dislike if present).
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "likes": 1, "dislikes": 0 }`

- **`POST /api/recordings/{recording_id}/dislike`** *(Auth required)*
  - **Description:** Dislike a recording (tracked per user; prevents duplicate dislikes and switches from like if present).
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "likes": 0, "dislikes": 1 }`

- **`POST /api/recordings/{recording_id}/report`** *(Auth required)*
  - **Description:** Report a recording for review (tracked per user to prevent duplicate reports).
  - **Request (optional JSON):** `{ "reason": "..." }`
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "reported": true }`

## Admin / Recording Review *(Auth + Admin role required; `403 Forbidden` otherwise)*

- **`GET /api/admin/recordings`**
  - **Description:** List submitted recordings for review, optionally filtered by status (`?status=pending|accepted|rejected`, defaults to `pending`).
  - **Response (`200 OK`):** `[{ "id": "<recording_id>", "user_id": "<user_id>", "book": "...", "chapter": 1, "verse": 1, "audio_url": "/api/recordings/<recording_id>/audio", "duration_ms": 4200, "status": "pending", "created_at": "..." }]`

- **`POST /api/admin/recordings/{recording_id}/accept`**
  - **Description:** Accept a pending recording so it becomes active in the live view and random verse lookups.
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "status": "accepted" }`

- **`POST /api/admin/recordings/{recording_id}/reject`**
  - **Description:** Reject a recording so it is excluded from the live view and random verse lookups.
  - **Response (`200 OK`):** `{ "id": "<recording_id>", "status": "rejected" }`

## Stats

- **`GET /api/stats`**
  - **Description:** Retrieve global stats including total **accepted** recordings and actively online users (current SSE stream connections).
  - **Response (`200 OK`):** `{ "total_recordings": 1234, "online_users": 42 }`

- **`GET /api/verses/{book}/{chapter}/{verse}/stats`**
  - **Description:** Retrieve **accepted** recording stats for a specific verse.
  - **Response (`200 OK`):** `{ "book": "John", "chapter": 3, "verse": 16, "recording_count": 7 }`

- **`GET /api/profile/stats`** *(Auth required)*
  - **Description:** Retrieve the logged-in user's personal activity stats: total recordings, total listens, unique verses listened to, and per-verse recording/listen counts.
  - **Response (`200 OK`):** `{ "total_recordings": 12, "total_listens": 150, "unique_verses_listened": 95, "recordings_by_verse": [{ "book": "John", "chapter": 3, "verse": 16, "count": 2 }], "listens_by_verse": [{ "book": "Genesis", "chapter": 1, "verse": 1, "count": 5 }] }`

- **`GET /api/profile/verses/{book}/{chapter}/{verse}/stats`** *(Auth required)*
  - **Description:** Retrieve the logged-in user's submitted recording count and live-feed listen count for a specific verse.
  - **Response (`200 OK`):** `{ "book": "John", "chapter": 3, "verse": 16, "recording_count": 2, "listen_count": 5 }`
