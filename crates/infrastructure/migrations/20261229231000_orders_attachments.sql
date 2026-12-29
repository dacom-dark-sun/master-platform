-- E05 (дополнение): фото-референсы заявки (FR21), чек к «Я оплатил» (FR26) и БД-инварианты сумм оплаты

ALTER TABLE orders
    ADD COLUMN IF NOT EXISTS reference_photos JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN IF NOT EXISTS payment_receipt_url TEXT;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_orders_paid_lte_total'
    ) THEN
        ALTER TABLE orders
            ADD CONSTRAINT chk_orders_paid_lte_total CHECK (paid_kopeks <= total_kopeks);
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_orders_prepay_lte_total'
    ) THEN
        ALTER TABLE orders
            ADD CONSTRAINT chk_orders_prepay_lte_total CHECK (prepay_kopeks <= total_kopeks);
    END IF;
END $$;
