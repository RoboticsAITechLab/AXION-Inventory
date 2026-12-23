//! Product catalogue performance benchmarks (1k, 10k, 50k products).
//!
//! Run explicitly with:
//! `cargo test --manifest-path core/Cargo.toml -p axion-storage --test catalog_bench --release -- --ignored --nocapture`

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axion_domain::{EntityId, UtcTimestamp};
use axion_storage::{
    Database, DatabaseConfig, ProductQuery, ProductSortField, ProductStatusFilter, SortDirection,
    ensure_default_business, list_products, list_units, run_migrations,
};
use rusqlite::params;
use std::time::Instant;
use tempfile::tempdir;

fn seed_products(db: &mut Database, biz_id: EntityId, unit_id: EntityId, count: i64) {
    let now = UtcTimestamp::now().epoch_millis();
    db.with_write_tx(|tx| {
        let mut stmt = tx.prepare(
            "INSERT INTO products (
                id, business_id, unit_id, sku, barcode, name, currency_code,
                cost_price_minor, sale_price_minor, tax_rate_bps,
                reorder_level_scaled, is_active, version, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'INR', ?7, ?8, 500, 10000, 1, 1, ?9, ?9)",
        )?;
        for i in 0..count {
            stmt.execute(params![
                EntityId::new_v7().as_bytes().as_slice(),
                biz_id.as_bytes().as_slice(),
                unit_id.as_bytes().as_slice(),
                format!("BENCH-{i:06}"),
                format!("0099{i:08}"),
                format!("Benchmark Product {i:06} Retail Pack"),
                1_000 + (i % 500) * 10,
                1_500 + (i % 500) * 15,
                now,
            ])?;
        }
        Ok(())
    })
    .unwrap();
}

#[test]
#[ignore = "Benchmark: run manually with --release -- --ignored --nocapture"]
fn benchmark_product_catalogue_scales() {
    for count in [1_000_i64, 10_000_i64, 50_000_i64] {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join(format!("bench_{count}.db"));
        let mut db = Database::open(&db_path, DatabaseConfig::default()).unwrap();
        run_migrations(&mut db).unwrap();
        let biz = ensure_default_business(&mut db, "Bench Store", "INR", "UTC").unwrap();
        let unit_id = list_units(&db, biz.id).unwrap()[0].id;

        let t_seed = Instant::now();
        seed_products(&mut db, biz.id, unit_id, count);
        let seed_ms = t_seed.elapsed().as_secs_f64() * 1000.0;

        let t_page1 = Instant::now();
        let p1 = list_products(
            &db,
            &ProductQuery {
                business_id: biz.id,
                search: None,
                category_id: None,
                brand_id: None,
                status: ProductStatusFilter::Active,
                sort_by: ProductSortField::Name,
                sort_dir: SortDirection::Asc,
                page: 1,
                page_size: 50,
            },
        )
        .unwrap();
        let page1_ms = t_page1.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(p1.total_count, count);

        let target_sku = format!("BENCH-{:06}", count / 2);
        let t_search = Instant::now();
        let found = list_products(
            &db,
            &ProductQuery {
                business_id: biz.id,
                search: Some(&target_sku),
                category_id: None,
                brand_id: None,
                status: ProductStatusFilter::Active,
                sort_by: ProductSortField::Name,
                sort_dir: SortDirection::Asc,
                page: 1,
                page_size: 25,
            },
        )
        .unwrap();
        let search_ms = t_search.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(found.total_count, 1);

        let db_size_kb = std::fs::metadata(&db_path).unwrap().len() / 1024;
        println!(
            "SCALE={count} | seed={seed_ms:.1}ms | page1(50)={page1_ms:.2}ms | search={search_ms:.2}ms | db_size={db_size_kb}KB"
        );
    }
}
