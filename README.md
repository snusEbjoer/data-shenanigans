# Usage
```bash
data-shenanigans -q "take col1, col2, sum(col3) - sum(col4) + 52 where col1 != 'smth' group_by col1, col2" -f example.csv
```
result will be like:

col1, col2, sum(col3) - sum(col4) + 52
notsmth, notsmth, 52
notsmth, notsmth, 42

rows: 2

# Idea
Basically sql over csv or any other format (only csv for now).
