/// Manages filtering and caching of data for queries, including sorting and filtering rules.
///
/// # Fields
/// - `sortColumn`: Optional column name to sort by.
/// - `startRow`: Optional starting row index for pagination.
/// - `endRow`: Optional ending row index for pagination.
/// - `firstNameFilterRule`: Optional filter rule for the first name.
/// - `lastNameFilterRule`: Optional filter rule for the last name.
/// - `cachedData`: Cache mapping row indices to vectors of data objects.
///
/// # Methods
/// - `reset`: Resets all filter and cache fields to their default values.
/// - `build`: Constructs a new `FilterManager` from a URI, extracting filter and sort parameters.
/// - `rebuild`: Updates the filter and sort parameters from a given URI.
/// - `mustFilterd`: Checks if any filtering or sorting is applied.
/// - `getSortQueryValueByKey`: Parses the sort query string to extract sorting rules.
/// - `getFilterruleQueryValueByColumn`: Parses the filter query string to extract filtering rules for each column.
/// - `buildSqlQueryExpression`: Constructs a SQL query expression based on the current filter and sort settings.
/// # Example
/// sortcols=first_name+asc&filtercols=[first_name,last_name]&first_name=contains+ka+AND+contains+n&last_name=notblank+OR+contains+Wei&startrow=20&endrow=40
use crate::Transformation::Query::UriFilterTableKey;
use dyn_fmt::AsStrFormatExt;
use std::collections::HashMap;
use Common::{Helper::Functions::to_static_str, Net::getUrlQueryValueByKey};
use Entities::Interfaces::IData::IData;

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum SortRule {
        #[default]
        Unknown = 0x0,
        ASC = 0x1,
        DESC = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum LogicalConjunctionKey {
        #[default]
        Unknown = 0x0,
        AND = 0x1,
        OR = 0x2,
    }
}

custom_derive! {
    #[derive(Debug, Default, EnumDisplay, EnumFromStr, Copy, Clone, Hash, Eq, PartialEq)]
    pub enum FilterFunctionKey {
        #[default]
        Unknown = 0x0,
        CONTAINS = 0x1,
        DOESNOTCONTAIN = 0x2,
        EQUALS = 0x3,
        DOESNOTEQUAL = 0x4,
        BEGINSWITH = 0x5,
        ENDSWITH = 0x6,
        BLANK = 0x7,
        NOTBLANK = 0x8,
    }
}

const FILTER_CONTAINS_PART: &'static str = "LIKE '%{}%'";
const FILTER_NOTCONTAINS_PART: &'static str = "NOT LIKE '%{}%'";
const FILTER_EQUALS_PART: &'static str = "= '{}'";
const FILTER_NOTEQUALS_PART: &'static str = "!= '{}'";
const FILTER_BEGINSWITH_PART: &'static str = "LIKE '{}%'";
const FILTER_ENDSWITH_PART: &'static str = "LIKE '%{}'";
const FILTER_BLANK_PART: &'static str = "IS NULL OR {} = ''";
const FILTER_NOTBLANK_PART: &'static str = "IS NOT NULL OR {} != ''";
const FILTER_STARTROW_PART: &'static str = "OFFSET {} ROWS";
const FILTER_ENDROW_PART: &'static str = "FETCH NEXT {} ROWS ONLY";

const SORT_ASC_PART: &'static str = "ORDER BY {} ASC";
const SORT_DESC_PART: &'static str = "ORDER BY {} DESC";

#[derive(Default)]
pub(crate) struct ColumnSort {
    pub columnName: String, // Column name with rule of sorting
    pub rule: SortRule,     // rule: ascent, descent
}

impl ColumnSort {
    fn build(rules: &str) -> Option<Self> {
        let columnName = rules
            .split('+')
            .nth(0)
            .map(|s| s.to_string())
            .unwrap_or_default();
        if !columnName.is_empty() {
            let mut this = ColumnSort::default();
            this.columnName = columnName;
            let rule = rules
                .split('+')
                .nth(1)
                .map(|s| s.to_string())
                .unwrap_or_default();

            if rule.contains(&SortRule::DESC.to_string().to_lowercase()) {
                this.rule = SortRule::DESC;
            } else if rule.contains(&SortRule::ASC.to_string().to_lowercase()) {
                this.rule = SortRule::ASC;
            }

            return Some(this);
        }

        None
    }
}

#[derive(Default)]
pub(crate) struct ColumnFilter {
    pub rule: Vec<(
        (String, Option<FilterFunctionKey>),
        Option<LogicalConjunctionKey>,
    )>, // filter regex and releated filtering function
}

impl ColumnFilter {
    fn build(rules: &'static str) -> Option<Self> {
        let mut this = ColumnFilter::default();
        let mut rule = Vec::new();

        let mut logicalKey = LogicalConjunctionKey::Unknown;
        if rules.contains(&LogicalConjunctionKey::AND.to_string().to_uppercase()) {
            logicalKey = LogicalConjunctionKey::AND;
        } else if rules.contains(&LogicalConjunctionKey::OR.to_string().to_uppercase()) {
            logicalKey = LogicalConjunctionKey::OR;
        }

        let locicalKeyStr = logicalKey.to_string().to_uppercase();

        let cnt = rules.split(&format!("+{}+", locicalKeyStr)).count();

        for i in 0..cnt {
            let leftRuleSearchString = rules
                .split(&format!("+{}+", locicalKeyStr))
                .nth(i)
                .map(|s| s.to_string())
                .as_ref()
                .and_then(|s| s.split('+').nth(1))
                .map(|s| s.to_string())
                .unwrap_or_default();

            let leftRuleSearchFunction = rules
                .split(&format!("+{}+", locicalKeyStr))
                .nth(i)
                .map(|s| s.to_string())
                .as_ref()
                .and_then(|s| s.split('+').nth(0))
                .map(|s| s.to_string().to_uppercase())
                .unwrap_or_default();

            let mut functionKey = None;
            let functionKeyResult = leftRuleSearchFunction.parse::<FilterFunctionKey>();
            if let Ok(function) = functionKeyResult {
                functionKey = Some(function);
            }

            if 0 == i {
                rule.push(((leftRuleSearchString, functionKey), None));
            } else {
                rule.push(((leftRuleSearchString, functionKey), Some(logicalKey)));
            }
        }

        if !rule.is_empty() {
            this.rule = rule;
            return Some(this);
        }

        None
    }
}

#[derive(Default)]
pub(crate) struct FilterManager<T>
where
    T: IData + Default + 'static,
{
    sortColumn: Option<ColumnSort>, // Vec<ColumnName>
    startRow: Option<i32>,
    endRow: Option<i32>,
    filterRules: Option<Vec<(String, ColumnFilter)>>, // map of column name and their filtering rules
    _cachedData: HashMap<i32, Vec<Box<T>>>,
}

impl<T> FilterManager<T>
where
    T: IData + Default + 'static,
{
    fn _reset(&mut self) {
        self.sortColumn = None;
        self.startRow = None;
        self.endRow = None;
        self.filterRules = None;
        self._cachedData = HashMap::default();
    }

    fn build(filter: &str) -> Self {
        let mut this = FilterManager::<T>::default();
        this.rebuild(filter);
        this
    }

    fn rebuild(&mut self, filter: &str) -> bool {
        let statFilter = to_static_str(filter.to_string());

        let sortResult =
            getUrlQueryValueByKey(statFilter, &UriFilterTableKey::SORTCOLS.to_string());
        self.sortColumn = match sortResult {
            Some(sortQuery) => self.getSortQueryValueByKey(&sortQuery),
            None => None,
        };

        if self.sortColumn.is_some() {
            self.filterRules = self.getFilterruleQueryValueByColumn(
                statFilter,
                &UriFilterTableKey::FILTERCOLS.to_string(),
            );
        }

        let startRow = getUrlQueryValueByKey(statFilter, &UriFilterTableKey::STARTROW.to_string());
        if let Some(row) = startRow {
            self.startRow = match row.parse::<i32>() {
                Ok(v) => Some(v),
                Err(_) => None,
            }
        }

        let endRow = getUrlQueryValueByKey(statFilter, &UriFilterTableKey::ENDROW.to_string());
        if let Some(row) = endRow {
            self.endRow = match row.parse::<i32>() {
                Ok(v) => Some(v),
                Err(_) => None,
            }
        }

        self.mustFilterd()
    }

    fn mustFilterd(&self) -> bool {
        self.sortColumn.is_some()
            || self.filterRules.is_some()
            || self.startRow.is_some()
            || self.endRow.is_some()
    }

    fn getSortQueryValueByKey(&self, sortQuery: &str) -> Option<ColumnSort> {
        ColumnSort::build(sortQuery)
    }

    fn getFilterruleQueryValueByColumn(
        &self,
        filterQuery: &'static str,
        filterKey: &str,
    ) -> Option<Vec<(String, ColumnFilter)>> {
        let filterResult = getUrlQueryValueByKey(filterQuery, filterKey).unwrap_or_default();
        if !filterResult.is_empty() {
            let trimmed = filterResult.trim_matches(&['[', ']'][..]);
            let columns = trimmed
                .split(",")
                .map(|s| s.trim().to_lowercase())
                .collect::<Vec<_>>();
            if !columns.is_empty() {
                let mut filterMap = Vec::new();

                for column in columns.iter() {
                    let colFilterRule =
                        getUrlQueryValueByKey(filterQuery, column).unwrap_or_default();
                    if !colFilterRule.is_empty() {
                        let columFilter = ColumnFilter::build(to_static_str(colFilterRule));
                        if let Some(filter) = columFilter {
                            filterMap.push((column.to_string(), filter));
                        }
                    }
                }

                if !filterMap.is_empty() {
                    return Some(filterMap);
                }
            }
        }

        None
    }

    fn buildSqlQueryExpression(&self, sqlHeader: &str) -> Option<String> {
        if self.mustFilterd() {
            let mut builder = string_builder::Builder::default();
            builder.append(sqlHeader);
            builder.append("(");

            if let Some(filterRules) = &self.filterRules {
                let mut filterRun = 0;
                let mut prevColumn: Option<String> = None;
                for (column, filter) in filterRules.iter() {
                    if prevColumn.is_some() && !prevColumn.as_ref().unwrap().eq(column) {
                        builder.append(")\nAND (");
                    }
                    for (key, logical) in filter.rule.iter() {
                        let filterPart = match key.1 {
                            Some(FilterFunctionKey::CONTAINS) => FILTER_CONTAINS_PART,
                            Some(FilterFunctionKey::DOESNOTCONTAIN) => FILTER_NOTCONTAINS_PART,
                            Some(FilterFunctionKey::EQUALS) => FILTER_EQUALS_PART,
                            Some(FilterFunctionKey::DOESNOTEQUAL) => FILTER_NOTEQUALS_PART,
                            Some(FilterFunctionKey::BEGINSWITH) => FILTER_BEGINSWITH_PART,
                            Some(FilterFunctionKey::ENDSWITH) => FILTER_ENDSWITH_PART,
                            Some(FilterFunctionKey::BLANK) => &FILTER_BLANK_PART.format(&[column]),
                            Some(FilterFunctionKey::NOTBLANK) => {
                                &FILTER_NOTBLANK_PART.format(&[column])
                            }
                            _ => continue, // Skip unknown filter functions
                        };

                        let filterComplete = filterPart.format(&[&key.0]);
                        if 0 == filterRun {
                            filterRun += 1;
                            builder.append(format!("({} {})", column, filterComplete));
                        } else {
                            if logical.is_none() {
                                builder.append(format!("({} {})", column, filterComplete));
                            } else {
                                builder.append(format!(
                                    " {} ({} {})",
                                    logical.unwrap().to_string().to_uppercase(),
                                    column,
                                    filterComplete
                                ));
                            }
                        }
                    }

                    prevColumn = Some(column.to_string());
                }
                builder.append(")");
            }

            if let Some(sort) = self.sortColumn.as_ref() {
                let sortRule = match sort.rule {
                    SortRule::ASC => SORT_ASC_PART,
                    SortRule::DESC => SORT_DESC_PART,
                    _ => "", // Skip unknown filter functions
                };
                let sortComplete = sortRule.format(&[&sort.columnName]);
                builder.append(format!("\n{}", sortComplete));
            }

            let mut startrow = 1;
            if let Some(start) = self.startRow {
                startrow = start;
                let offset = FILTER_STARTROW_PART.format(&[&(startrow - 1).to_string()]);
                builder.append(format!("\n{}", offset));
            }

            if let Some(end) = self.endRow {
                let fetchNext = FILTER_ENDROW_PART.format(&[&(end - startrow + 1).to_string()]);
                builder.append(format!("\n{}", fetchNext));
            }

            return Some(builder.string().unwrap());
        }

        None
    }
}

pub(crate) mod CacheFactory {
    use crate::CachedFilterManager::FilterManager;
    use std::sync::{Mutex, OnceLock};
    use welds::{state::DbState, Client, Row, WeldsError};
    use Common::Database::MsSqlWorker::fetchDataAsync;
    use Entities::Interfaces::IData::IData;

    pub(crate) struct SingletonReader<T>
    where
        T: IData + Default + 'static,
    {
        /*
         * This field represents the inner
         */
        pub inner: Mutex<FilterManager<T>>,
    }

    /*
     * This function returns the instance
     */
    fn getInstance<T>(
        instance: &'static OnceLock<SingletonReader<T>>,
        uri: Option<&str>,
    ) -> &'static SingletonReader<T>
    where
        T: IData + Default + 'static,
    {
        instance.get_or_init(|| SingletonReader::<T> {
            inner: Mutex::new(FilterManager::<T>::build(uri.unwrap_or_default())),
        })
    }

    pub fn createFilterManager<T>(instance: &'static OnceLock<SingletonReader<T>>, uri: &str)
    where
        T: IData + Default + 'static,
    {
        let s = getInstance::<T>(instance, Some(uri));
        let _manager = s.inner.lock().unwrap();
    }

    pub fn _rebuild<T>(instance: &'static OnceLock<SingletonReader<T>>, filter: &str)
    where
        T: IData + Default + 'static,
    {
        let s = getInstance::<T>(instance, None);
        let mut manager = s.inner.lock().unwrap();
        manager.rebuild(filter);
    }

    pub async fn getFilterResults<T, D>(
        instance: &'static OnceLock<SingletonReader<T>>,
        sqlHeader: &'static str,
        filter: &str,
        rebuild: bool,
        transaction: &dyn Client,
    ) -> anyhow::Result<Vec<DbState<D>>, WeldsError>
    where
        T: IData + Default + 'static,
        D: TryFrom<Row>,
        WeldsError: From<<D as TryFrom<Row>>::Error>,
    {
        let s = getInstance(instance, None);
        let mut manager = s.inner.lock().unwrap();
        if rebuild {
            // Rebuild the filter manager if needed
            manager.rebuild(filter);
        }

        let expression = manager.buildSqlQueryExpression(sqlHeader);
        if let Some(sqlQueryExpression) = expression.as_ref() {
            let patients = fetchDataAsync::<D>(sqlQueryExpression, &[], transaction).await?;
            return Ok(patients);
        }

        Err(WeldsError::InsertFailed(
            "getFilterResults not implemented yet".to_string(),
        ))
    }
}
