import structlog

logger = structlog.get_logger()


def process_payment(order_id: str):
    logger.info("processing_payment", order_id=order_id)
