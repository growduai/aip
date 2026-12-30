ALTER TABLE people ADD COLUMN gender TEXT;
ALTER TABLE people ADD COLUMN birth_month TEXT;
ALTER TABLE people ADD COLUMN fixed_age INTEGER CHECK (fixed_age BETWEEN 0 AND 150 AND birth_month IS NULL OR fixed_age IS NULL);
