ALTER TABLE tracks ADD COLUMN album_artist_sort TEXT NOT NULL DEFAULT '';
CREATE INDEX IF NOT EXISTS index_track_album_artist ON tracks (album_artist);
