"""Opt-in streaming chart ordinals keep real source milliseconds and rollback."""
import pytest
import pine_compat


def test_external_ordered_events_require_opt_in_and_keep_the_external_ledger():
    source='//@version=6\nstrategy("Events",calc_on_every_tick=true)\nplot(time)\nplot(bar_index)\nplot(strategy.position_size)'
    program=pine_compat.compile_script(source)
    for ordered in (False,True):
        session=program.external_session(scheduled=True,ordered_chart=ordered)
        for index in range(2):
            bar=dict(time=1501,open=10,high=11,low=10,close=11,volume=1)
            if index and not ordered:
                with pytest.raises(ValueError,match='invalid external stream bar'):session.begin_bar(bar,bar_state='realtime')
                break
            session.begin_bar(bar,bar_state='realtime')
            account=dict(time=1501,position_size=index,position_avg_price=10 if index else None,equity=1000,initial_capital=1000,netprofit=0,openprofit=0)
            session.observe(dict(evaluation=dict(bar=bar,account=account,event_time_ms=1510+index,confirmed=True),
                context=dict(bar_state='realtime',trigger='bar_close',is_new=True)))
            session.commit_bar()
        if ordered:
            output=session.snapshot()['output']
            assert output['plots'][0]['values']==[1501,1501]
            assert output['plots'][1]['values']==[0,1]
            assert output['plots'][2]['values']==[0,1]
            assert 'strategy' not in output
