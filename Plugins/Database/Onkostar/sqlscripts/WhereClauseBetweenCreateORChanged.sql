WHERE ((tmpTable.created > '{parameter1}' AND tmpTable.created <= '{parameter2}')
   OR  (tmpTable.changed > '{parameter1}' AND tmpTable.changed <= '{parameter2}'))