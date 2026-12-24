-- Never attribute a legacy task to a later commit.
ALTER TABLE tasks ADD COLUMN person_revision TEXT;
