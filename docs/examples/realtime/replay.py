"""Run the same synthetic timeline as the CLI example with an installed wheel."""
import csv
import json
from pathlib import Path

import pine_compat

HERE = Path(__file__).resolve().parent


def read(name):
    return (HERE / name).read_text(encoding="utf-8")


def main():
    history = [
        {k: int(v) if k == "time" else float(v) for k, v in row.items()}
        for row in csv.DictReader(read("history.csv").splitlines())
    ]
    clocks = [int(value) for value in read("clocks.txt").splitlines()]
    first, *rest = json.loads(read("updates.json"))["updates"]
    settings = json.loads(read("properties.json"))
    program = pine_compat.compile_script(read("orders.pine")).with_strategy_properties(
        initial_capital=settings["initialCapital"],
        calc_on_every_tick=settings["calcOnEveryTick"],
        calc_on_order_fills=settings["calcOnOrderFills"],
        process_orders_on_close=settings["processOrdersOnClose"],
    )
    session = program.realtime_session()
    live = session.seed_open(
        [*history, first["bar"]],
        execution_times=[*clocks, first["executionTime"]],
        opening_update=first["openingUpdate"],
    )
    assert not session.confirmed_result()["strategy"]["trades"]
    replica = session.replica()

    def sample(snapshot):
        return [plot["values"][-1] for plot in snapshot["plots"]]

    observed = [sample(live)]
    for update in rest:
        apply = {"forming": session.apply_forming, "confirmed": session.apply_confirmed}
        replica.apply(apply[update["kind"]](update["bar"], execution_time=update["executionTime"]))
        observed.append(sample(replica.result()))

    assert observed == [[1, 1, 0, 145000], [2, 0, 1, 148000],
                        [3, 2, 1, 151000], [4, 2, 1, 180000]]
    assert replica.result() == session.result() == session.confirmed_result()
    orders = replica.result()["strategy"]["orders"]
    assert [order["price"] for order in orders] == [100, 106, 108]
    print("pass,position,closed,execution_time")
    for row in observed:
        print(*row, sep=",")


if __name__ == "__main__":
    main()
