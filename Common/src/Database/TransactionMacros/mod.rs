//! This module provides macros for handling database transactions in a consistent and reusable way.
//!
//! # Modules
//!
//! - `database_reading_transactions`: Contains macros for read-only database transactions.
//! - `database_writing_transactions`: Contains macros for write (persist) and result-based database transactions.
//!
//! ## Macros
//!
//! ### `run_reading_repo_transaction!`
//! Executes a read-only database transaction using the provided connector, repository type, and asynchronous operation.
//! Handles transaction commit/rollback and error mapping, returning a boxed `IDataRepository`.
//!
//! ### `run_persist_repo_transaction!`
//! Executes a write (persist) database transaction, optionally notifies cache on success, and handles error reporting.
//! Returns a boxed `IDataRepository` with the result or error state.
//!
//! ### `run_result_repo_transaction!`
//! Executes a database transaction that returns the number of affected rows, formats a success message, and handles errors.
//! Optionally notifies cache on success and returns a boxed `IDataRepository` with the result or error state.
//!
//! # Features
//!
//! - `support_cache`: When enabled, notifies the cache of dataset changes after successful write transactions.
//!
//! # Usage
//!
//! These macros are intended to be used within the context of database operation handlers to ensure consistent transaction management and error handling.
pub mod database_reading_transactions {
    #[macro_export]
    macro_rules! run_reading_repo_transaction {
        (
            $fn_name:expr,
            $connector:expr,
            $request:expr,
            $repo_ty:ty,
            $error_message:expr,
            | $repository:ident,
            $transaction:ident | $future_expr:expr
        ) => {
        {
        async_std::task::block_on(async {
            match $connector.begin().await {
                Ok($transaction) => {
                    let mut $repository = Box::new(<$repo_ty>::default());

                    let result = $future_expr.await;
                    let mapped_result = match result {
                        Ok(_) => Ok(()),
                        Err(err) => Err(err),
                    };

                    match mapped_result {
                        Ok(()) => {
                            let _ = $transaction.commit().await;
                            Some($repository as Box<dyn IDataRepository>)
                        }
                        Err(err) => {
                            let _ = $transaction.rollback().await;
                            Some(make_error_repo(
                                $fn_name,
                                &$request.userFunction,
                                $error_message,
                                err,
                            ))
                        }
                    }
                }
                Err(err) => Some(make_error_repo(
                    $fn_name,
                    &$request.userFunction,
                    "Could not start database transaction",
                    err,
                )),
            }
        })
        }
        };
    }
}

pub mod database_writing_transactions {
    #[macro_export]
    macro_rules! run_persist_repo_transaction {
        (
            cache1 = $instance1:expr,
            cache2 = $instance2:expr,
            $fn_name:expr,
            $connector:expr,
            $request:expr,
            $username:expr,
            $user_message:expr,
            | $repository:ident,
            $transaction:ident | $future_expr:expr
        ) => {
        {
        async_std::task::block_on(async {
            let mut $repository = Box::new(PersistDataRepository::default());

            match $connector.begin().await {
                Ok($transaction) => {
                    match $future_expr.await {
                        Ok(_) => {
                            let _ = $transaction.commit().await;
                            #[cfg(feature = "support_cache")]
                            crate::Filtering::CachedFilterManager::cache_factory::notify_dataset_changed($instance1, $username, true);
                            #[cfg(feature = "support_cache")]
                            crate::Filtering::CachedFilterManager::raw_cache_factory::notify_dataset_changed($instance2, $username, true);
                            Some($repository as Box<dyn IDataRepository>)
                        }
                        Err(err) => {
                            let _ = $transaction.rollback().await;
                            build_persist_error_repo(
                                $fn_name,
                                &$request.userFunction,
                                $user_message,
                                err,
                                &mut $repository,
                            );
                            Some($repository as Box<dyn IDataRepository>)
                        }
                    }
                }
                Err(err) => {
                    build_persist_error_repo(
                        $fn_name,
                        &$request.userFunction,
                        "Error while starting transaction.",
                        err,
                        &mut $repository,
                    );
                    Some($repository as Box<dyn IDataRepository>)
                }
            }
        })
        }
        };
    }

    #[macro_export]
    macro_rules! run_result_repo_transaction {
        (
            cache1 = $instance1:expr,
            cache2 = $instance2:expr,
            $fn_name:expr,
            $connector:expr,
            $request:expr,
            $username:expr,
            $success_message:expr,
            $error_message:expr,
            | $transaction:ident | $future_expr:expr
        ) => {
        {
        async_std::task::block_on(async {
            match $connector.begin().await {
                Ok($transaction) => match $future_expr.await {
                    Ok(affected_rows) => {
                        let _ = $transaction.commit().await;
                        #[cfg(feature = "support_cache")]
                        crate::Filtering::CachedFilterManager::cache_factory::notify_dataset_changed($instance1, $username, true);
                        #[cfg(feature = "support_cache")]
                        crate::Filtering::CachedFilterManager::raw_cache_factory::notify_dataset_changed($instance2, $username, true);

                        let mut repository = Box::new(ResultDataRepository::default());
                        repository.result = Some(Box::new(ResultData {
                            id: Uuid::default(),
                            result: format!($success_message, affected_rows),
                        }));

                        Some(repository as Box<dyn IDataRepository>)
                    }
                    Err(err) => {
                        let _ = $transaction.rollback().await;
                        Some(make_error_repo(
                            $fn_name,
                            &$request.userFunction,
                            $error_message,
                            err,
                        ))
                    }
                },
                Err(err) => Some(make_error_repo(
                    $fn_name,
                    &$request.userFunction,
                    "Error while starting transaction.",
                    err,
                )),
            }
        })
        }
        };
    }
}
