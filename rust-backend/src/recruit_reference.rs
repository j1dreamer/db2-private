//! Recruitment prizes transcribed from the current production reference tables.
use serde_json::{json, Value};

pub const SCORES: [i64; 8] = [100, 300, 500, 1000, 2000, 5000, 10000, 20000];
fn reward(id: i64, count: i64) -> Value {
    json!({"entityId":id,"count":count,"extra":{}})
}
fn chest(id: i64, count: i64) -> Value {
    json!({"entityId":351,"count":count,"extra":{"id":id}})
}
pub fn pool(name: &str) -> Option<Vec<Value>> {
    let rows: Vec<(i64, i64, i64)> = match name {
        "scorePoint2" => vec![
            (724, 1, 10),
            (50600, 20, 40),
            (50600, 10, 100),
            (39, 2, 130),
            (91, 1, 1000),
            (325, 1, 500),
            (39, 1, 300),
            (354, 5, 900),
            (354, 1, 1800),
            (50670, 10, 1300),
            (50680, 10, 1300),
            (50320, 10, 1300),
            (50280, 10, 1300),
        ],
        "scorePoint3" => [
            82501, 82601, 82302, 81202, 80803, 81602, 80401, 81701, 80704, 80302,
        ]
        .into_iter()
        .map(|id| (id, 5, 1))
        .collect(),
        _ => return None,
    };
    let mut out: Vec<Value> = rows
        .into_iter()
        .map(|(id, n, w)| json!({"entityId":id,"count":n,"extra":{},"weight":w}))
        .collect();
    if name == "scorePoint2" {
        out[0]["entityId"] = json!(351);
        out[0]["extra"] = json!({"id":90000030});
    }
    Some(out)
}
pub fn ranking(name: &str) -> Vec<Value> {
    match name {
        "scorePoint2"=>[(1,3000,3,800,100),(2,2500,2,600,80),(3,2000,2,300,60)].into_iter().map(|(rank,limit,chests,boxes,essence)|json!({"rankBegin":rank,"rankEnd":rank,"limit":limit,"rewards":[chest(90000030,chests),reward(354,boxes),reward(39,essence)]})).collect(),
        "scorePoint3"=>[(1,3000,11),(2,2500,9),(3,2000,8)].into_iter().map(|(rank,limit,count)|json!({"rankBegin":rank,"rankEnd":rank,"limit":limit,"rewards":[chest(90000010,count),chest(90000020,count)]})).collect(),
        _=>vec![],
    }
}
pub fn milestones(name: &str) -> Option<Vec<Value>> {
    let ticket = match name {
        "scorePoint2" => 91,
        "scorePoint3" => 92,
        _ => return None,
    };
    let boxes = [
        90000010, 90000010, 90000010, 90000010, 90000020, 90000020, 90000030, 90000030,
    ];
    let counts = [1, 3, 5, 10, 20, 50, 100, 200];
    Some(
        boxes
            .into_iter()
            .zip(counts)
            .map(|(id, n)| json!([chest(id, 1), reward(ticket, n)]))
            .collect(),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn x7_values_match_reference() {
        let reference: Value =
            serde_json::from_str(include_str!("../tests/fixtures/recruit_x7_python.json")).unwrap();
        for name in ["scorePoint2", "scorePoint3"] {
            assert_eq!(json!(pool(name).unwrap()), reference[name]["pool"]);
            assert_eq!(json!(ranking(name)), reference[name]["ranking"]);
            assert_eq!(
                json!(milestones(name).unwrap()),
                reference[name]["milestones"]
            );
            assert_eq!(json!(SCORES), reference[name]["scores"]);
        }
        let black = pool("scorePoint2").unwrap();
        assert_eq!(
            black
                .iter()
                .map(|r| r["weight"].as_i64().unwrap())
                .sum::<i64>(),
            9980
        );
        assert_eq!(black[0]["extra"]["id"], 90000030);
        assert_eq!(pool("scorePoint3").unwrap().len(), 10);
        assert_eq!(milestones("scorePoint2").unwrap()[7][1], reward(91, 200));
        assert_eq!(ranking("scorePoint3")[0]["rewards"][1], chest(90000020, 11));
        assert!(pool("scorePoint1").is_none());
    }
}
