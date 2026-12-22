# NurseMate features and data model

Status: agreed scope (2026-12-20). Built so far: demo sign-in, viewing nurses and groups, patients with their health information, treatments, scheduling cares, the personal and group calendars, handover notes, prescription photos, editing one's profile, account deletion, starting, joining and leaving a practice, and the audit log. Open questions are listed at the end.

NurseMate is for **self-employed (independent) nurses who give care at patients' homes**, working alone or as a group of nurses sharing patients.

All examples, fixtures, seeds and screenshots use **demo data only**. Patient health information is sensitive personal health data: see "Data protection" below and the guardrails in `CLAUDE.md`.

## Features

1. **Patients**: create, view, edit and archive patients, with their health information.
2. **Treatments**: define the treatments a patient receives: type, duration and the action the nurse must perform.
3. **Nurses**: manage the nurse team and their contact details.
4. **Group calendar**: one view of all scheduled care for all nurses (day, week and month views, filter by nurse or area). The group is the nurses who share patients, for example the members of one practice.
5. **Personal calendar**: the signed-in nurse sees only the care assigned to them.
6. **Prescriptions**: take or pick a photo of a paper prescription and attach it to the patient (and optionally to a treatment).
7. **Medical handover**: nurses of the same practice leave handover notes on a patient, so the next nurse knows what was done and what to watch.

## Entities

Every entity also has `id` (UUID), `created_at`, `updated_at` and `created_by`/`updated_by` for auditing.

### Patient

| Field | Type | Notes |
|---|---|---|
| `first_name` | string | required |
| `last_name` | string | required |
| `birth_date` | date | required |
| `location` | home address | where care is given: street, postal code, city, country, plus access notes (door code, floor). Sensitive personal data |
| `health_information` | structured (see below) | sensitive personal health data. Encrypted, access logged |
| `archived_at` | timestamp, nullable | soft delete; hard deletion follows the retention policy |
| `group_id` | reference | the group of nurses that shares the patient |
| `version` | integer | raised on each change; a change based on an older version is refused, so two nurses cannot overwrite each other |

### Health information (structured, part of Patient)

Each list item is its own record so it can be added, edited and removed separately, with its earlier versions kept in `record_history`. The audit log records who did what, but never holds field values.

| Field | Type | Notes |
|---|---|---|
| `allergies` | list of {`substance`, `reaction`, `severity` (mild, moderate, severe)} | severe allergies are highlighted on every visit |
| `conditions` | list of {`name`, `since` (date, optional), `notes`} | diagnoses and chronic conditions |
| `medications` | list of {`name`, `dosage`, `frequency`, `prescribed_by`, `start_date`, `end_date`} | current and past medications |
| `general_practitioner` | {`name`, `phone`, `email`, `address`, `professional_id` (optional, for example RPPS number in France)} | the patient's GP (family doctor), contacted for prescriptions and follow-up |
| `emergency_contact` | {`name`, `relationship`, `phone`} | person to call |
| `notes` | text, optional | anything that does not fit above |

Field lists may later use standard codes (for example SNOMED CT or ATC), but plain names are enough for the first version.

### Treatment

| Field | Type | Notes |
|---|---|---|
| `patient_id` | reference | the patient receiving it |
| `type` | enum or string | for example injection, dressing, medication, vitals check |
| `duration_minutes` | integer | default length of one care (1 minute to 24 hours); used to pre-fill a care's end |
| `action` | text | what the nurse must do |
| `start_date` / `end_date` | date | period the treatment runs |
| `recurrence` | rule, optional | times of day in the practice's local time and a step in days, for example `{"times": ["08:00", "19:00"], "every_days": 1}`; the app uses it to propose cares |
| `prescription_id` | reference, optional | the prescription this treatment carries out (same patient) |
| `version` | integer | goes up with each change; a change based on an older version is refused |

Changing a treatment's dates is refused while some of its cares (other than cancelled ones) would fall outside them. Each earlier version is kept in `record_history`.

### Prescription

| Field | Type | Notes |
|---|---|---|
| `patient_id` | reference | required |
| `prescriber_name` | string | usually the GP |
| `prescribed_on` | date | date on the prescription |
| `valid_until` | date, nullable | end of validity |
| `pages` | list of {`object_key`, `content_type`, `size_bytes`, `sha256`} | one or more pages, in order; files live in the private prescriptions S3 bucket, never in the database. The object key holds ids only (`prescriptions/<patient id>/<page id>`) |
| `notes` | text, optional | |

Photo handling: the iOS app takes the photo with the camera (or picks one) and uploads it straight to S3 through a short-lived pre-signed URL issued by the API after checking the nurse's access. Photos are encrypted with KMS, the bucket is private with no public access, and photos are only viewed through short-lived pre-signed URLs. The app does not save prescription photos to the photo library or iCloud and removes local copies after upload. JPEG or HEIC, metadata (EXIF, GPS) stripped before upload, maximum 10 MB per page.

Upload steps: the app asks the API for a page (`POST /v1/prescriptions/{id}/pages`) and gets an upload URL valid for 5 minutes, sends the photo there with a PUT, then calls `POST /v1/prescription-pages/{id}/complete`. The API then reads the object back, checks its size and that its first bytes are a JPEG or HEIC, and stores its size and SHA-256; a file that fails the check is deleted. Only completed pages are listed. A photo is viewed through `GET /v1/prescription-pages/{id}/photo`, which returns a link valid for 5 minutes and is written to the audit log. The app re-draws each photo as a JPEG, which drops all its metadata, and caps the long side at 3,000 pixels. Prescriptions are not edited or deleted, so the record stays complete.

A treatment links to the prescription it carries out with `treatments.prescription_id` (optional for now), rather than the prescription naming one treatment: one prescription often covers several treatments. The prescription must be the same patient's.

Locally, `compose.yaml` runs SeaweedFS as a private S3 stand-in, and the API creates its bucket. In AWS, Terraform creates the bucket.

### Handover note

| Field | Type | Notes |
|---|---|---|
| `patient_id` | reference | required |
| `care_id` | reference, nullable | the care it reports on |
| `author_nurse_id` | reference | who wrote it |
| `written_at` | timestamp | |
| `done` | text | what was done (care given, observations, vitals) |
| `to_watch` | text, optional | what the next nurse should check or do |
| `priority` | enum | normal, important |
| `corrects_id` | reference, nullable | the earlier note this one corrects; a note is corrected at most once (correct the correction after that) |
| `read_by` | list of {`nurse_id`, `read_at`} | shows who has read it; the author counts as a reader |

Handover notes are visible to all nurses of the practice who care for the patient, shown newest first on the patient and on the next care. The Handover tab shows a badge with the number of unread notes of the last 30 days (`GET /v1/handovers/unread/count`, at most 100). The app checks it when it opens, every minute while it is open, and after a note is marked as read. The count carries no patient data, so checking it is not written to the audit log; opening the notes is. Notes are not edited after the fact: corrections are added as a new note, so the record stays reliable. The database refuses any change or deletion of a note or of a read, and checks that a note's care and corrected note belong to the same patient.

Built so far: the patient's notes (with a swipe to correct one) and a Handover tab listing the unread notes of the last 30 days across the practice's current patients. Not yet built: showing notes on the next care, and linking a note to a care from the app (the API already accepts `care_id`).

### Nurse

| Field | Type | Notes |
|---|---|---|
| `first_name` | string | required |
| `last_name` | string | required |
| `phone_number` | string | E.164 format |
| `email` | string | unique; used for sign-in |
| `location` | address | the nurse's practice or base address, used to plan rounds |
| `deleted_at` | timestamp, nullable | set when the nurse deletes their account |

Profile: each nurse edits their own name, phone number and practice address from Profile, in the app (`PATCH /v1/me`). Fields left out stay as they are; `"phone_number": null` removes the number. The phone must be in international (E.164) format, which the app checks before saving. The email is the sign-in identity and is not changed here. Each change is written to the audit log.

Account deletion (App Store guideline 5.1.1(v)): a nurse deletes their own account from Profile, in the app (`DELETE /v1/me`). It is refused while they still have planned cares that haven't ended (code `planned_cares_remain`) or are the only nurse of a practice that has patients who aren't archived (`only_nurse_of_practice`), so no patient is left without care. Deleting erases the nurse's name (shown as "Former nurse"), email, phone number and address, their sign-in and every session, and removes them from every practice. The row keeps its id, so the care record stays complete and attributed as the nursing rules require: cares, handover notes and prescriptions they wrote stay, shown as written by a former nurse. A database check makes sure a deleted nurse holds no contact details, and the deletion is written to the audit log. Erasing those records too follows the retention policy, not the account.

### Care

A care is one scheduled session of a treatment for a patient. It is what both calendars display. Every care **must** have a start, an end and a treatment.

| Field | Type | Notes |
|---|---|---|
| `treatment_id` | reference, **required** | the treatment given; also gives the patient, type and action |
| `start` | timestamp, **required** | stored in UTC, shown in local time |
| `end` | timestamp, **required** | must be after `start`; pre-filled as `start` + the treatment's duration, and the nurse can change it |
| `nurse_id` | reference, required | assigned nurse |
| `status` | enum | planned, done, missed, cancelled |
| `done_at`, `note` | nullable | `done_at` is set by the server when the status becomes done; the note says what was done or why not |
| `version` | integer | as for treatments |

Validation (API and database): a care without `treatment_id`, `start` or `end` is rejected, and `end > start` is enforced with a check constraint. A care's start and end fall within its treatment's `start_date` and `end_date`, in the practice's time zone (`practice_groups.time_zone`, Europe/Paris by default), a care lasts at most 31 days, and its nurse must belong to the patient's group. A database trigger enforces these whoever writes the care. Cares are never deleted: a care that won't happen is cancelled, and every earlier version is kept in `record_history`.

Relations: a patient has many treatments, prescriptions and handover notes; a treatment has many cares; a nurse is assigned many cares.

## Calendars

- **Group calendar**: every care for every nurse, coloured by nurse, filterable by nurse, patient and location.
- **Personal calendar**: the cares where `nurse_id` is the signed-in nurse, in round order. This is the iOS app's home screen, with a button that opens the patient's address in Maps.
- **First and last day of a care stand out** in both calendars. When a care spans several days, its first day and its last day are drawn differently from the days in between: a "Start" marker and a solid left edge on the first day, an "End" marker and a solid right edge on the last day, and a lighter fill for the days between. A care that starts and ends on the same day shows both markers. Markers use an icon and a text label as well as colour, so they stay clear with VoiceOver and for colour-blind users.
- Built so far: the personal calendar is the first tab of the iOS app, a week at a time, with a switch to the group calendar, which names each care's nurse. The group calendar can be filtered by nurse, by patient and by town (the patient's home town, ignoring case and accents) from its toolbar; the filter applies to the week already loaded, so it asks the API for nothing more, and "Show all" clears it. In the group calendar each nurse has a colour, used for the care's day marker and the icon next to the nurse's name; colours follow the team list (eight system colours that adapt to dark mode), and the name is always shown, so colour is never the only cue. Round order (decided 2026-12-21): a nurse's day is in the order of the cares' start times. "Today's round" on the personal calendar lists the nurse's visits that start today, numbered, with cares at the same home within 15 minutes of each other joined into one stop and cancelled cares left out. The next stop still to visit is marked "Next". Each stop has a "Directions" button that opens Apple Maps for that address; the address leaves the app only when the nurse taps it. Reordering by hand and routes suggested by distance were set aside: the second would send patient addresses to a geocoding service, which needs a data protection review first.
- The API returns at most 62 days of cares per request, and logs which patients' cares were listed.
- Calendars show the minimum patient data needed (name, location, action). Full health information opens only on demand, and that access is logged.

## Data protection

- Health information, home addresses, prescription photos and handover notes are encrypted at rest (KMS) and in transit, and never logged, cached in analytics, sent to third parties or stored in iCloud.
- Access is role-based and limited to nurses who need it; every read or change of patient data is written to an audit log.
- The iOS app keeps only what it needs offline, in encrypted storage, and clears it on sign-out.
- French rules apply (see the French health regulations principle in `CLAUDE.md`): HDS-certified hosting in the Ireland region (eu-west-1), backup copies in Stockholm (eu-north-1), all copies in the EEA, GDPR and CNIL guidance, medical secrecy, Pro Santé Connect for nurse sign-in, and INS for patient identity once integrated.

## Roles and assignment

- There is a single role: **nurse**. There is no coordinator or admin role.
- Nurses create and assign cares themselves: to themselves, or to another nurse in their group (for example to cover an absence).
- Every nurse in a group can see and edit the group's patients, treatments and cares; every change is recorded in the audit log.
- Each nurse manages their own profile; inviting a nurse into a group and removing one is done by any member of that group.

Practices (built): any nurse can start a practice (`POST /v1/groups`) and is its first member. Any member invites a colleague from Team, with a one-time code (`POST /v1/groups/{id}/invites`): ten characters without look-alikes (no 0, O, 1, I or L), shown as `XXXXX-XXXXX`, valid once for 48 hours. The code is shown once and only its SHA-256 is stored; a practice has at most 10 unused codes. The colleague types it in Team (`POST /v1/invites/accept`), which ignores case, spaces and dashes; after 5 wrong codes in 15 minutes, joining is paused. Each nurse can leave a practice (`POST /v1/groups/{id}/leave`), except while they have planned cares for its patients or are its only nurse while it has patients. Creating, inviting, joining and leaving are written to the audit log. Any member can rename the practice (`PATCH /v1/groups/{id}`) and take another nurse out of it (`DELETE /v1/groups/{id}/members/{nurse_id}`), for example one who has stopped working with it; that is refused while the nurse has planned cares for its patients (code `nurse_has_planned_cares`). A removal is written to the audit log twice under the same request, once for the practice and once for the nurse.
